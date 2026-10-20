extends Control

@onready var _root: Main = get_tree().get_root().get_node("Main")

var map_name_dropdown: OptionButton = null
var age_name_dropdown: OptionButton = null
var map_description_label: Label = null
var map_preview: GameManager

# Called when the node enters the scene tree for the first time.
func _ready():
	map_name_dropdown = %Map
	age_name_dropdown = %Age
	map_description_label = %Map_Desc
	%Frame_Control.visible = false

func _on_navigate() -> void:
	if not _root.is_online_game:
		var lobby : GameLobby = _root.lobby
		lobby.refresh_lobby()
	
	# Add a dropdown to select the age
	var age_names = ENUMS.AGE.keys().map(func(x):return x.capitalize())
	age_names.erase("Unset")
	age_name_dropdown.clear()
	for age_name in age_names:
		age_name_dropdown.add_item(age_name)
	# Only the host can select the age
	age_name_dropdown.disabled =  _root.is_online_game and not _root.is_host
	Utils.disconnect_all(age_name_dropdown)
	age_name_dropdown.item_selected.connect(synchronize_dropdownsx)
	
	# Add a dropdown for the map name.
	var file_names := []
	file_names.assign(DirAccess.open("res://Maps").get_files())
	var map_names = file_names.map(func(x): return x.capitalize().replace(".txt", ""))
	map_name_dropdown.clear()
	for map_name in map_names:
		map_name_dropdown.add_item(map_name)
	
	# Select a random map name.
	var random_map_name = map_names.pick_random()
	map_name_dropdown.select(map_names.find(random_map_name))
	
	# Only the host can select the map
	map_name_dropdown.disabled = _root.is_online_game and not _root.is_host
	Utils.disconnect_all(map_name_dropdown)
	map_name_dropdown.item_selected.connect(synchronize_dropdownsx)
	
	# Description of the map
	var map_description_text = MapReader.read_map(random_map_name.to_snake_case())["description"]
	map_description_label.text = map_description_text
	load_map_preview(random_map_name.to_snake_case())
	
	# Start menu button
	var button = %Lobby_Start_Game
	# Only the host can choose to start the game
	button.disabled = _root.is_online_game and not _root.is_host
	Utils.disconnect_all(button)
	button.pressed.connect(validate_input_and_start_game)
	
	# Load menu button
	button = %Load_Saved_Game
	# Only the host can choose to start the game
	button.disabled = _root.is_online_game and not _root.is_host
	Utils.disconnect_all(button)
	button.pressed.connect(func(): rpc("sync_load_game"))
	
	# Button to regenerate the randomized map.
	Utils.disconnect_signal(%Regenerate, %Regenerate.pressed)
	%Regenerate.pressed.connect(generate_map)
	
	# Game option button configuration
	for node in %Map_Options.get_children():
		# Disabling enabling game options for non hots
		node.disabled = _root.is_online_game and not _root.is_host
		# Connect option buttons with synchronize_dropdowns
		Utils.disconnect_all(node)
		node.pressed.connect(synchronize_dropdowns)
	
	# Synchronize the current state of the menu
	if _root.is_online_game and not _root.is_host:
		# Get the host to push it's state to everyone else
		var err = rpc_id(1, "synchronize_dropdowns")
		if err:
			printerr("Failed to synchronize dropdowns in level select. RpcErr: %s" % [err])

# Delete previously generated random maps.
# This is so if a user clicks on the generate map button repeatedly,
# we don't fill the map folder with maps that are never played.
var prev_rand_map_name := ""
func generate_map() -> void:
	var map_JSON = MAP_GENERATOR.create_map(Vector2i(50, 50))
	var map_name = MapNameGenerator.generate_name()
	
	# Delete previous random map names
	if prev_rand_map_name != "":
		var dir = DirAccess.open("res://Maps/")
		dir.remove(map_name + ".txt")
		Utils.remove_dropdown_text(map_name_dropdown, prev_rand_map_name)
	prev_rand_map_name = map_name
	
	# Add new map name to the dropdown.
	map_name_dropdown.add_item(map_name)
	Utils.set_dropdown_text(map_name_dropdown, map_name)
	
	# Slime UI visualisation.
	%Frame_Control.visible = true
	%Frames.max_value = MAP_GENERATOR.slime_animation_data.size() - 1
	%Frames.set_value_no_signal(%Frames.max_value)
	%Frames_Label.text = "Frame #" + str(%Frames.max_value + 1) + ":"
	%Map_Info.visible = false
	playing = false
	current_index = MAP_GENERATOR.slime_animation_data.size() - 1
	inspect_mode = false
	
	# Saving the new random map.
	MapReader.write_map(map_name, map_JSON)
	load_map_preview(map_name)

func _iteration_drag_start() -> void:
	playing = false
	%Inspect_Play.set_pressed_no_signal(false)

func _iteration_drag_end(changed: bool) -> void:
	if not changed:
		return
	
	_inspect_at_iteration(%Frames.value)

# 30 FPS
var frame_delta := 0.0
var playing := false
func _process(delta: float):
	if not playing:
		return
	
	var PLAYBACK_SPEED := 1.0/10
	frame_delta += delta
	if frame_delta >= PLAYBACK_SPEED:
		current_index += 1
		_inspect_at_iteration(current_index)
		frame_delta = 0

func _on_inspect_prev_frame() -> void:
	if current_index <= 0:
		return
	playing = false
	%Inspect_Play.set_pressed_no_signal(false)
	
	current_index -= 1
	_inspect_at_iteration(current_index)

func _on_inspect_next_frame() -> void:
	if current_index >= MAP_GENERATOR.slime_animation_data.size():
		return
	playing = false
	%Inspect_Play.set_pressed_no_signal(false)
	
	current_index += 1
	_inspect_at_iteration(current_index)

func _on_inspect_play(toggle: bool) -> void:
	# Restart the player if they reached the 
	if current_index >= MAP_GENERATOR.slime_animation_data.size():
		current_index = 0
	playing = toggle

func _on_inspect_restart() -> void:
	current_index = 0
	playing = true
	%Inspect_Play.set_pressed_no_signal(true)

const MAX_DEPOSITION := 10.0
const MIN_DEPOSITION := 1.0
var inspect_mode := false
var current_index := 0
var map_size := Vector2i.ZERO
const SLIME_PREFAB : PackedScene = preload("res://Scenes/Map Generation/MapGen_Slime.tscn")
const SLIME_DEPOSITION : PackedScene = preload("res://Scenes/Map Generation/MapGen_Slime_Deposition.tscn")
var slimes : Array[TextureRect] = []
func _inspect_at_iteration(index: int) -> void:
	if not index < MAP_GENERATOR.slime_animation_data.size():
		playing = false
		%Inspect_Play.set_pressed_no_signal(false)
		return
	
	if not inspect_mode:
		var iteration_map := MAP_GENERATOR.recent_roadless_map.duplicate()
		map_size = iteration_map["map_size"] as Vector2i
		iteration_map["spawn_positions"] = []
		inspect_mode = true
		
		load_map_preview(Utils.get_dropdown_selection(map_name_dropdown).to_snake_case(), iteration_map)
	
	%Frames_Label.text = "Frame #" + str(index + 1) + ":"
	%Frames.set_value_no_signal(index)
	var two_tuple = MAP_GENERATOR.slime_animation_data[index]
	var slime_tiles = two_tuple[0]
	var deposition_strength = two_tuple[1]
	
	# Process the tuple data
	var map_tile_node : TileMap = map_preview.get_node("%Tilemap_Map") as TileMap
	var tileset_size : Vector2i = map_tile_node.tile_set.tile_size
	# Remove the old slime nodes and deposition tiles
	Utils.free_and_remove_children(map_tile_node)
	
	for row in range(map_size.y):
		for col in range(map_size.x):
			var pos := Vector2i(row, col)
			
			# Obtain the alpha of the tile based on the deposition
			# Scales it to [0, 1] based on const parameters
			var deposition := deposition_strength[row][col] as float
			var alpha := clampf(inverse_lerp(MIN_DEPOSITION, MAX_DEPOSITION, deposition), 0.0, 1.0)
			
			var deposition_tile : Polygon2D = SLIME_DEPOSITION.instantiate() as Polygon2D
			map_tile_node.add_child(deposition_tile)
			deposition_tile.position = pos * tileset_size
			
			var c := Color.PURPLE
			c.a = alpha
			deposition_tile.self_modulate = c
			deposition_tile.z_index = 1
	
	# Draw the tiles that have slimes on them
	for pos in slime_tiles:
		var slime : TextureRect = SLIME_PREFAB.instantiate() as TextureRect
		
		# Added to the Tilemap as a child so that they scale properly
		map_tile_node.add_child(slime)
		slime.position = pos * tileset_size
	
	current_index = index

func get_game_options() -> GameOptionsStruct:
	var options := GameOptionsStruct.new()
	for node: CheckBox in %Map_Options.get_children():
		options.sett(node.name.to_snake_case(), node.button_pressed)
	options.map_name = Utils.get_dropdown_selection(map_name_dropdown).to_snake_case()
	options.age = Utils.str_to_enum(ENUMS.AGE, Utils.get_dropdown_selection(age_name_dropdown)) as ENUMS.AGE
	options.replay_mode = false
	return options

func set_game_options(options: GameOptionsStruct) -> void:
	Utils.set_dropdown_text(map_name_dropdown, options.map_name.capitalize())
	Utils.set_dropdown_text(age_name_dropdown, Utils.enum_to_str(ENUMS.AGE, options.age).capitalize())
	
	# +1 because the drop down doesn't count UNSET
	map_preview.update_game_age(options.age)
	load_map_preview(options.map_name)
	map_description_label.text = MapReader.read_map(options.map_name)["description"]
	for node: CheckBox in %Map_Options.get_children():
		node.button_pressed = options.gett(node.name.to_snake_case())

func synchronize_dropdownsx(_x) -> void:
	synchronize_dropdowns()

@rpc("any_peer")
func synchronize_dropdowns() -> void:
	var err = rpc("synchronize_dropdowns_real", get_game_options().to_json())
	if err:
		printerr("Failed to synchronize dropdowns in level select. RpcErr: %s" % [err])
		@warning_ignore("assert_always_false")
		assert(false)

@rpc("any_peer", "call_local")
func synchronize_dropdowns_real(game_options: Dictionary) -> void:
	var options := GameOptionsStruct.from_json(game_options)
	set_game_options(options)
	%Preview.visible = not options.blackmap

# The map preview in the MainMenu is made to accomodate a 10x10 map.
# All maps are scaled based on this value. A 20x20 map will be scaled by half
const MAP_PREVIEW_DEFAULT_SCALE : float = 10.0
const MAP_BORDER_DEFAULT_SIZE : Vector2 = Vector2(868, 868)
const MAP_PREVIEW_DEFAULT_POS : Vector2 = Vector2(43, -512)
func load_map_preview(map_name: String, force_json: Dictionary = {}) -> void:
	if map_preview != null and (map_preview.map_name == map_name and force_json.is_empty()):
		return
	
	Utils.free_and_remove_children(%Preview)
	if force_json.is_empty():
		map_preview = GameManager.create_preview(_root, map_name, %Age.selected + 1)
	else:
		map_preview = GameManager.create_preview_from_json(_root, force_json)
	_root.game = map_preview
	
	if force_json.is_empty():
		map_preview.update_spawn_combatants()
		map_preview.update_spawns()
	
	%Preview.add_child(map_preview)
	
	%Map_Preview.scale = Vector2(map_preview.map_size) / Utils.vec_max(map_preview.map_size)
	map_preview.scale = (MAP_PREVIEW_DEFAULT_SCALE / Utils.vec_max(map_preview.map_size)) * Vector2.ONE
	
	var adjusted_position : Vector2 = MAP_PREVIEW_DEFAULT_POS \
		+ ((MAP_BORDER_DEFAULT_SIZE - MAP_BORDER_DEFAULT_SIZE * %Map_Preview.scale) / 2.0)
	%Map_Preview.position = adjusted_position
	%Preview.position = adjusted_position

# Returns an array of 3 tuples containing player enum, team enum and civ enum
func get_player_mapping_from_UI() -> Array:
	return _root.lobby.lobby_players.map(func(p: LobbyPlayer):
		return p.to_mapping_struct())

func validate_input_and_start_game() -> void:
	synchronize_dropdowns()
	var err = rpc("validate_input_and_start_game_real")
	if err: printerr("Failed to validate and start inputs in level select. RpcErr: %s" % [err])

@rpc("call_local")
func validate_input_and_start_game_real() -> void:
	var players: Array = get_player_mapping_from_UI()
	players = players.filter(func(x: PlayerUIMappingStruct): return x.playing)
	
	# Check that at least two players are present
	if len(players) < ConstData.MIN_PLAYERS:
		_root.create_notification_real("WARNING: At least 2 ready players are needed.")
		return
	
	# Check that all players are ready in an lobby.
	# Maybe you'd want to add spectating players in the future?
	if _root.is_online_game and len(players) != len(_root.lobby.lobby_players):
		_root.create_notification_real("WARNING: ALL players in the lobby need to be ready.")
		return
	
	# Check that there are at least 2 teams
	var team_names = players.map(func(x: PlayerUIMappingStruct): return x.team)
	if len(HashSet.neww(team_names)) < ConstData.MIN_TEAMS:
		_root.create_notification_real("WARNING: At least 2 unique teams are needed.")
		return
	
	# Check that all ready players have a unique spawn_point
	var unique_spawns = players.map(func(x: PlayerUIMappingStruct): return x.spawn)
	if len(HashSet.neww(unique_spawns)) != len(players):
		_root.create_notification_real("WARNING: ALL ready players need their own spawn point.")
		return
	
	for spawn : int in players.map(func(x: PlayerUIMappingStruct): return x.spawn):
		if spawn > map_preview.spawn_count - 1:
			_root.create_notification_real("WARNING: Someone chose a spawn that isn't on the map!")
			return
	
	# Ensure that the ordering makes sense
	var orderings = players.map(func(x: PlayerUIMappingStruct): return x.ordering)
	orderings.sort()
	var expected_orderings = range(1, len(players)+1)
	if orderings != expected_orderings:
		_root.create_notification_real("WARNING: Expected orderings %s, but found orderings %s" % [expected_orderings, orderings])
		return
	
	var options := get_game_options()
	var gm := GameManager.create_game_manager("", _root, options)
	_root.game = gm
	gm.init_map(true)
	gm.init_default_players(players, options.age, false)
	
	_root.get_node("%Game").add_child(gm)
	_root.menu._on_enter_game()

@rpc("call_local", "authority")
func sync_load_game() -> void:
	_root.menu._on_navigate_game_load()

@rpc("call_local")
func sync_back_to_lobby() -> void:
	_root.menu._on_navigate_game_lobby()
