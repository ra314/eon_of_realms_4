extends Node2D
class_name GameManager

var _root: Main
var logger: Logger
var uiManager: UiManager

var selected_combatant: Combatant:
	get:
		return selected_combatant
	set(value):
		selected_combatant = value
		update_label()
var selected_tile_pos: Vector2i:
	get:
		return selected_tile_pos
	set(value):
		if selected_tile_pos in AUTO.vec_2_tile:
			AUTO.vec_2_tile[selected_tile_pos].is_selected = false
		selected_tile_pos = value
		if selected_tile_pos in AUTO.vec_2_tile:
			AUTO.vec_2_tile[selected_tile_pos].is_selected = true
var selected_tile: Tile:
	get: return AUTO.vec_2_tile[selected_tile_pos]
	set(_value): pass

var input_allowed := false
const input_frequency := 0.1
var time_since_last_input := 0.0
var state: ENUMS.GAME_STATE = ENUMS.GAME_STATE.UNSET:
	get:
		return state
	set(value):
		state = value

var players: Array:
	# Introduced randomisation to prevent any code from depending on the order.
	get:
		var p_array = %Players.get_children()
		p_array.shuffle()
		return p_array
	set(_value): pass

var player_enum_to_player : Dictionary = {}

var curr_player: Player = null
var me_player: Player:
	get: 
		if _root.is_online_game: return player_enum_to_player[_root.me.player_name]
		else: return curr_player
	set(_value): pass

# Game Options
var is_black_map_enabled: bool
var is_fog_of_war_enabled: bool
var are_civ_specials_enabled: bool
var are_heros_enabled: bool
var are_random_events_enabled: bool
var are_consumable_resources_enabled: bool
var are_turn_timers_enabled: bool
var is_replay_mode_enabled: bool

### MAP EDITOR VARS ###
var editor_tile_type: ENUMS.TILE_TYPE
var editor_resource: ENUMS.RESOURCE
var editor_unit: ENUMS.COMBATANT_NAME
var editor_player: ENUMS.PLAYER_NAME
###   ###   ###

var map_name: String
var game_tilemap: TileMap
var tilemap_highlighter: TileHighlighter
var save_dir: DirAccess
@export var purpose: ENUMS.GAME_MANAGER_PURPOSE

var pop_up_handler: PopUpHandler

func init_basic(_save_dir_name: String, root: Main,
	game_options: GameOptionsStruct, _purpose: ENUMS.GAME_MANAGER_PURPOSE) -> GameManager:
	logger = Logger.new().init(self)
	uiManager = UiManager.new()
	clear_autoloads()
	
	is_black_map_enabled = game_options.blackmap
	is_fog_of_war_enabled = game_options.fog_of_war
	are_civ_specials_enabled = game_options.civ_specials
	are_heros_enabled = game_options.heros
	are_random_events_enabled = game_options.random_events
	are_consumable_resources_enabled = game_options.consumable_resources
	are_turn_timers_enabled = game_options.turn_timers
	is_replay_mode_enabled = game_options.replay_mode
	map_name = game_options.map_name
	
	purpose = _purpose
	_root = root
	
	# Creating a save directory
	if purpose == ENUMS.GAME_MANAGER_PURPOSE.STANDARD:
		if _save_dir_name == "": 
			save_dir = SaveManager.pick_new_save_dir(map_name)
		else:
			if not DirAccess.dir_exists_absolute(_save_dir_name):
				var err = DirAccess.make_dir_absolute(_save_dir_name)
				assert(not err)
			save_dir = DirAccess.open(_save_dir_name)
	
	game_tilemap = get_node("Tilemap_Map")
	game_tilemap.clear()
	tilemap_highlighter = TileHighlighter.new().init(game_tilemap)
	add_child(tilemap_highlighter)
	
	# Create a fake tile for convienience
	%Tiles.add_child(Tile.create_tile(ENUMS.TILE_TYPE.ROAD, Vector2i(-1,-1), self))
	return self

# The number of available spawn positions on the selected map.
# Used for validation.
var spawn_count: int
# Player: Array[Node2D]
var player_to_map_combatant : Dictionary = {}
# Spawn_Index: Array[Node2D]
var spawn_to_map_combatant : Dictionary = {}
func add_combatant_from_map_data(combatant_name: ENUMS.COMBATANT_NAME, pos: Vector2i, 
		player: Player, spawn_index: int):
	if combatant_name in ConstData.UNIT_NAME_TO_DATA or combatant_name == ENUMS.COMBATANT_NAME.HERO:
		# If heros are not enabled, convert a hero into a militia
		if combatant_name == ENUMS.COMBATANT_NAME.HERO:
			if are_heros_enabled:
				combatant_name = Hero.get_hero_for_civ(player.civ_enum)
			else:
				combatant_name = ENUMS.COMBATANT_NAME.MILITIA
		# If the unit is a militia, convert it to the base unit for that age
		if combatant_name in ConstData.AGE_TO_STARTING_UNIT.values():
			combatant_name = ConstData.AGE_TO_STARTING_UNIT[preview_age]
		var new_unit := Unit.create_unit(combatant_name, pos, self, player, 
				false, false, false, ConstData.MAX_HEALTH, 0, false, false, [], "")
		%Combatants.add_child(new_unit)
		
		player_to_map_combatant[player.player_name].append(new_unit)
		spawn_to_map_combatant[spawn_index].append(new_unit)
		player.selected_tile_pos_before_turn_end = new_unit.P.tile_pos
	else:
		var new_building := Building.create_building(combatant_name, pos, self, 
			player, false, false, false, ConstData.MAX_HEALTH, 
			false, false, false, "")
		
		%Combatants.add_child(new_building)
		
		player_to_map_combatant[player.player_name].append(new_building)
		spawn_to_map_combatant[spawn_index].append(new_building)

func init_default_players(_player_infos: Array, _starting_age_enum: ENUMS.AGE, is_non_functional: bool) -> void:
	# Add a dummy player
	var dummy_player : Player = Player.create_player(ENUMS.PLAYER_NAME.UNSET, \
		ENUMS.AGE.UNSET, \
		self, \
		ENUMS.CIV.UNSET, \
		ENUMS.TEAM_NAME.UNSET, \
		ENUMS.TEAM_COLOR.BLUE, \
		-1, is_non_functional)
	%Players.add_child(dummy_player)
	_sorted_players.resize(_player_infos.size())
	player_enum_to_player[ENUMS.PLAYER_NAME.UNSET] = dummy_player
	for pi: PlayerUIMappingStruct in _player_infos:
		var new_player := Player.create_player(pi.player, _starting_age_enum, self, pi.civ, pi.team, pi.color, pi.ordering, is_non_functional)
		%Players.add_child(new_player)
		player_enum_to_player[pi.player] = new_player
		new_player.order = pi.ordering
		
		for tech in ConstData.TECH_NAME_TO_DATA.keys():
			var data : TechData = ConstData.TECH_NAME_TO_DATA[tech]
			var tech_age = data.age
			if tech_age < _starting_age_enum:
				new_player.techs[tech] = true
		
		var map := MapReader.read_map(map_name)
		var spawn_index : int = pi.spawn
		
		# Make sure the spawn index is valid
		if spawn_index < map["spawn_positions"].size():
			player_to_map_combatant[new_player.player_name] = []
			spawn_to_map_combatant[spawn_index] = []
			
			for pos in map["spawn_positions"][spawn_index]:
				var combatant_name = map["spawn_positions"][spawn_index][pos]
				add_combatant_from_map_data(combatant_name, pos, new_player, spawn_index)
	
	var curr_player_info : PlayerUIMappingStruct = Utils.array_custom_min(_player_infos, func(o1: PlayerUIMappingStruct, o2: PlayerUIMappingStruct): \
		return o1.ordering < o2.ordering)
	curr_player = player_enum_to_player[curr_player_info.player]

var map_size: Vector2i
func init_map(spawn_resources: bool) -> void:
	var tiles_and_resources = Tile.create_map(MapReader.read_map(map_name), self, 
		spawn_resources, are_consumable_resources_enabled)
	
	for tile in tiles_and_resources["tiles"]:
		%Tiles.add_child(tile)
	# Adding a fake tile at (-1,-1) for book keeping
	%Tiles.add_child(Tile.create_tile(ENUMS.TILE_TYPE.OCEAN, -Vector2i.ONE, self))
	for resource in tiles_and_resources["resources"]:
		%Resources.add_child(resource)
	map_size = tiles_and_resources["map_size"]

func init_map_from_json(json: Dictionary) -> void:
	var tiles_and_resources = Tile.create_map(json, self, true, \
		are_consumable_resources_enabled)
	
	for tile in tiles_and_resources["tiles"]:
		%Tiles.add_child(tile)
	# Adding a fake tile at (-1,-1) for book keeping
	%Tiles.add_child(Tile.create_tile(ENUMS.TILE_TYPE.OCEAN, -Vector2i.ONE, self))
	for resource in tiles_and_resources["resources"]:
		%Resources.add_child(resource)
	map_size = tiles_and_resources["map_size"]

func clear_autoloads():
	AUTO.vec_2_building.clear()
	AUTO.vec_2_resource.clear()
	AUTO.vec_2_tile.clear()
	AUTO.vec_2_unit.clear()

func init_preview(root: Main, _map_name: String, age: ENUMS.AGE) -> GameManager:
	clear_autoloads()
	_root = root
	purpose = ENUMS.GAME_MANAGER_PURPOSE.MAP_PREVIEW
	are_consumable_resources_enabled = true
	map_name = _map_name
	
	game_tilemap = get_node("Tilemap_Map")
	game_tilemap.clear()
	tilemap_highlighter = TileHighlighter.new().init(game_tilemap)
	add_child(tilemap_highlighter)
	$CanvasLayer.visible = false
	%Camera2D.enabled = false
	%Background.visible = false
	
	init_map(true)
	
	init_default_players(get_lobby_player_infos(), age, true)
	
	# Spawn points are visible when on the game lobby.
	%Spawns.visible = true
	update_spawns()
	
	# Make the spawn label size bigger in the preview screen.
	resize_spawns(SPAWN_PREVIEW_SIZE)
	return self

static func create_preview_from_json(root: Main, json: Dictionary) -> GameManager:
	var GAME_MANAGER_NODE : GameManager = ScenePreloader.GAME_MANAGER_SCENE.instantiate() as GameManager
	return GAME_MANAGER_NODE.init_preview_from_json(root, json)

func init_preview_from_json(root: Main, json: Dictionary) -> GameManager:
	clear_autoloads()
	_root = root
	purpose = ENUMS.GAME_MANAGER_PURPOSE.MAP_PREVIEW
	are_consumable_resources_enabled = true
	
	game_tilemap = get_node("Tilemap_Map")
	game_tilemap.clear()
	tilemap_highlighter = TileHighlighter.new().init(game_tilemap)
	add_child(tilemap_highlighter)
	$CanvasLayer.visible = false
	%Camera2D.enabled = false
	%Background.visible = false
	
	init_map_from_json(json)
	return self

func get_lobby_player_infos() -> Array:
	return _root.lobby.lobby_players.map(func(p: LobbyPlayer):
		return p.to_mapping_struct())

static func create_preview(root: Main, _map_name: String, age: ENUMS.AGE) -> GameManager:
	var GAME_MANAGER_NODE : GameManager = ScenePreloader.GAME_MANAGER_SCENE.instantiate() as GameManager
	return GAME_MANAGER_NODE.init_preview(root, _map_name, age)

static func create_game_manager(
	_save_dir_name: String, 
	root: Main, 
	game_options: GameOptionsStruct,
	_purpose: ENUMS.GAME_MANAGER_PURPOSE = ENUMS.GAME_MANAGER_PURPOSE.STANDARD) -> GameManager:
	var GAME_MANAGER_NODE = ScenePreloader.GAME_MANAGER_SCENE.instantiate() as GameManager
	return GAME_MANAGER_NODE.init_basic(_save_dir_name, root, game_options, _purpose)

func init_popup_handler():
	pop_up_handler = PopUpHandler.new().init(
		[PopUpStruct.init(
			ENUMS.POP_UP.NONE, 
			Node2D.new(), 
			func(): pass, 
			func(): pass),
		PopUpStruct.init(
			ENUMS.POP_UP.EMPIRE_REVIEW, 
			%Empire_Review_Pop_Up, 
			func(): pass, 
			show_empire_review_build_up),
		PopUpStruct.init(
			ENUMS.POP_UP.LIBRARY,
			%Library,
			func(): pass,
			func(): pass),
		PopUpStruct.init(
			ENUMS.POP_UP.RESEARCH,
			%Research_Pop_Up,
			show_research_tear_down,
			show_research_build_up),
		PopUpStruct.init(
			ENUMS.POP_UP.END_DAY,
			$"CanvasLayer/Confirm End Day",
			func(): pass,
			func(): end_day(false)),
		PopUpStruct.init(
			ENUMS.POP_UP.STATS,
			%LineChart,
			%LineChart.tear_down,
			func(): %LineChart.build_up(SaveManager.load_game_stats(save_dir), "food_production")),],
		logger
	)

func _on_resume() -> void:
	%Leave_Prompt.visible = false
	
	if are_turn_timers_enabled and not _root.is_online_game:
		pause_game_real(false)

func _on_leave() -> void:
	%Leave_Prompt.visible = true
	
	if are_turn_timers_enabled and not _root.is_online_game:
		pause_game_real(true)

func _on_press_escape() -> void:
	if %Leave_Prompt.visible:
		_on_resume()
	else:
		_on_leave()

# Called when the node enters the scene tree for the first time.
# Sorted by ordering of the players
var _sorted_players : Array = []
var lobby : GameLobby = null
func _ready() -> void:
	match purpose:
		ENUMS.GAME_MANAGER_PURPOSE.MAP_EDITOR:
			return
		ENUMS.GAME_MANAGER_PURPOSE.LIBRARY_VIEWER:
			return
		ENUMS.GAME_MANAGER_PURPOSE.MAP_PREVIEW:
			get_node("Camera2D").enabled = false
			return
		ENUMS.GAME_MANAGER_PURPOSE.STANDARD:
			pass
		ENUMS.GAME_MANAGER_PURPOSE.UNSET:
			assert(false)
	
	hide_corner_pop_ups()
	
	%Resume.pressed.connect(_on_resume)
	%Leave.pressed.connect(_root.hard_reboot)
	
	_root.has_game_started = true
	# UI Connections
	%"Sync Camera Button".button_up.connect(toggle_camera_sync)
	%"Layer Toggler".button_up.connect(toggle_layer)
	%"Unit Toggler".button_up.connect(toggle_through_units)
	%"Vision Revealer".button_up.connect(show_combatant_vision_range)
	
	# PopUps
	init_popup_handler()
	%"Empire Review Button".button_up.connect(func(): pop_up_handler.pressed(ENUMS.POP_UP.EMPIRE_REVIEW, []))
	%"Read Library".button_up.connect(func(): pop_up_handler.pressed(ENUMS.POP_UP.LIBRARY, []))
	%Research_Pop_Up.get_node("%Done").button_up.connect(func(): show_research(null))
	%"End Day Button".button_up.connect(func(): pop_up_handler.pressed(ENUMS.POP_UP.END_DAY, []))
	%EndDayYes.button_up.connect(func(): pop_up_handler.pressed(ENUMS.POP_UP.END_DAY, []))
	%EndDayNo.button_up.connect(func(): pop_up_handler.pressed(ENUMS.POP_UP.END_DAY, []))
	%"View Stats".button_up.connect(func(): pop_up_handler.pressed(ENUMS.POP_UP.STATS, []))
	
	%"End Day Button".disabled = true
	%EndDayYes.button_up.connect(func(): end_day(true))
	
	%"Continue Replay".button_up.connect(continue_replay)
	# Start up actions
	%Library.initialize(self, me_player)
	update_label()
	
	lobby = _root.lobby
	lobby.setup_game(self)
	curr_player.start_day()
	
	for _combatant in AUTO.get_all_combatants():
		var combatant: Combatant = _combatant
		if is_black_map_enabled:
			combatant.clear_blackmap_by_looking_around()
		if is_fog_of_war_enabled:
			combatant.clear_fog_of_war_in_LOS()
	show_visible_entities()
	if is_black_map_enabled or is_fog_of_war_enabled:
		%"Sync Camera Button".visible = false
		if not is_replay_mode_enabled:
			%"View Stats".visible = false
	if not is_fog_of_war_enabled:
		%"Vision Revealer".visible = false
	if not _root.is_online_game:
		%"Sync Camera Button".visible = false
	if not is_replay_mode_enabled:
		%"Continue Replay".visible = false
	if are_turn_timers_enabled:
		%Pause_Button.visible = not _root.is_online_game or _root.is_host
		%Pause_Button.toggled.connect(pause_game)
	else:
		%Pause_Button.visible = false
	%Background.visible = true

	update_spawns()
	resize_spawns(SPAWN_DEFAULT_SIZE)
	%Show_Spawns.toggled.connect(show_spawns)

func update_spawn_combatants() -> void:
	Utils.free_and_remove_children(%Combatants)
	spawn_to_map_combatant.clear()
	player_to_map_combatant.clear()
	init_default_players(get_lobby_player_infos(), preview_age, true)

var COLOR_SPAWN_UNIT_READY : Color = Color.WHITE
var COLOR_SPAWN_UNIT_WAIT : Color = Color(1.0, 1.0, 1.0, 0.5).darkened(.35)
func update_spawns() -> void:
	var spawns_done : Array[int] = []
	for lobby_player : LobbyPlayer in _root.lobby.lobby_players:
		if lobby_player.player_spawn in spawn_to_map_combatant:
			for combatant in spawn_to_map_combatant[lobby_player.player_spawn]:
				if lobby_player.player_spawn in spawns_done:
					# Avoid rendering combatants who are sharing the same spawn as another player
					combatant.visible = false
					continue
				
				combatant.P.set_gray(not lobby_player.ready)
			spawns_done.append(lobby_player.player_spawn)
	
	for spawn : SpawnPoint in %Spawns.get_children():
		spawn.visible = false
		var lobby_player : LobbyPlayer = null
		for p in _root.lobby.lobby_players:
			if lobby_player:
				continue
			
			# +1 since it has to correlate with ENUMS.PLAYER_NAME
			# Excluding ENUMS.PLAYER_NAME.UNSET
			var spawn_index : int = p.player_spawn + 1
			
			# Order only affects the who's turn it will be in-game
			# Players will now have to choose their spawn point manually.
			if _root.is_online_game and spawn_index == spawn.player_name:
				lobby_player = p
			elif not _root.is_online_game and spawn_index == spawn.player_name:
				lobby_player = p
		
		if not lobby_player and _root.is_online_game:
			# In multiplayer games, if no one is there to take that spawn.
			# It should show UNSET instead.
			spawn.set_spawn_name("UNSET")
		else:
			var player_name: ENUMS.PLAYER_NAME
			var player_string: String
			if lobby_player:
				player_name = lobby_player.player_name
				player_string = lobby_player.get_nickname()
				spawn.visible = _root.is_online_game or lobby_player.ready
			else:
				player_name = spawn.player_name
				player_string = Utils.enum_to_str(ENUMS.PLAYER_NAME, player_name)
				spawn.visible = false
			spawn.set_spawn_name(player_string)

var preview_age : ENUMS.AGE = ENUMS.AGE.DARK
func update_game_age(new_age: ENUMS.AGE) -> void:
	preview_age = new_age
	update_spawn_combatants()

func end_day(is_confirmed: bool) -> void:
	if not is_current_player():
		return
	%Research_Pop_Up.visible = false
	%Empire_Review_Pop_Up.visible = false
	
	if not is_confirmed:
		var msg = ""
		var curr_player_units = AUTO.get_all_units().filter(
			func(x): return x.P.player == curr_player)
		var unmoved_curr_player_units = curr_player_units.filter(
			func(x): return not x.has_moved_this_turn)
		if len(unmoved_curr_player_units) > 0:
			msg += "You have units remaining which have not moved.\n"
			focus_onto_combatant(unmoved_curr_player_units[0].P)
		for tech_enum in ConstData.TECH_NAME_TO_DATA.keys():
			# Stop entirely if you've researched anything at all.
			if curr_player.has_researched_today:
				break
			# Skip techs from previous ages since we don't want to bother
			# the player with continual reminders of them.
			if ConstData.TECH_NAME_TO_DATA[tech_enum].age != curr_player.age:
				continue
			# Skip techs that you can't research due to cost to lack of buildings.
			if TechTree.can_research(tech_enum, curr_player) != "":
				continue
			msg += "You haven't performed a research today.\n"
			break
		if msg:
			msg += "Are you sure you want to end the day?"
			%EndDayText.text = msg
			return
		else:
			pop_up_handler.pressed(ENUMS.POP_UP.END_DAY, [])
		
	var err = rpc("end_day_real")
	if err: logger.log_rpc_error("end_day_real", err)
	err = rpc("assert_sync_status",JSON.parse_string(JSON.stringify(to_json(), "", true)).hash())
	if err: logger.log_rpc_error("assert_sync_status", err)
	
	pop_up_handler.curr_pop_up = null

@rpc("any_peer", "call_local")
func assert_sync_status(their_hash: int) -> void:
	var my_hash = JSON.parse_string(JSON.stringify(to_json(), "", true)).hash()
	assert(my_hash == their_hash)

@rpc("any_peer", "call_local")
func end_day_real() -> void:
	logger.log_rpc("end_day_real", {}, self)
	curr_player.end_day()
	lobby.switch_to_next_player()
	curr_player.start_day()
	update_label()
	# Audio to alert the player that it's their turn.
	if _root.is_online_game:
		if is_current_player():
			$AudioStreamPlayer2D.play()
	
	close_ui_actions()

func close_ui_actions() -> void:
	if not selected_combatant:
		return
	
	if not selected_combatant.menu:
		return
	
	# End any ongoing UI actions
	match state:
		ENUMS.GAME_STATE.SELECTING_COMBATANT_TO_ATTACK:
			var attackable_combatants = selected_combatant.C.get_attackable_combatants()
			tilemap_highlighter.turn_off_highlight(attackable_combatants.map(func(x: Combatant): return x.tile_pos))
		ENUMS.GAME_STATE.SELECTING_UNIT_TO_MERGE:
			var mergable_units = selected_combatant.C.get_mergable_units()
			tilemap_highlighter.turn_off_highlight(mergable_units.map(func(x: Unit): return x.P.tile_pos))
		ENUMS.GAME_STATE.SELECTING_UNIT_TO_HEAL:
			var healable_combatants = selected_combatant.C.get_healable_combatants()
			tilemap_highlighter.turn_off_highlight(healable_combatants.map(func(x: Combatant): return x.tile_pos))
		ENUMS.GAME_STATE.SELECTING_UNIT_TO_CONVERT:
			var convertible_combatants = selected_combatant.C.get_convertible_combatants()
			tilemap_highlighter.turn_off_highlight(convertible_combatants.map(func(x: Combatant): return x.tile_pos))
		ENUMS.GAME_STATE.MOVING:
			selected_combatant.tile.press_self()
			selected_combatant.get_menu_action_and_del(0)
			selected_combatant.C.perform_selected_action_string("cancel")
		ENUMS.GAME_STATE.SELECTING_ACTION:
			selected_combatant.get_menu_action_and_del(0)
			selected_combatant.C.perform_selected_action_string("cancel")
	selected_combatant = null
	state = ENUMS.GAME_STATE.UNSET

const BACKGROUND_TILE_SIZE : Vector2 = Vector2(64, 64)
func _process(delta) -> void:
	%Background.position = - %Background.pivot_offset \
		+ snapped(%Camera2D.position, BACKGROUND_TILE_SIZE * 4)
	
	# print("ROUND TRIP TIME")
	# print(_root.peer.get_peer(_root.player_id_2_name.keys()[1]).get_statistic(ENetPacketPeer.PEER_ROUND_TRIP_TIME))
	# Preventing mouse input repeats
	time_since_last_input += delta
	if time_since_last_input > input_frequency:
		input_allowed = true
		time_since_last_input = 0

func update_label() -> void:
	%Player_Food.text = str(me_player.food)
	%Player_Gold.text = str(me_player.gold)

func show_research(player: Player) -> void:
	if not is_current_player():
		return
	pop_up_handler.pressed(ENUMS.POP_UP.RESEARCH, [player])
	return

func show_research_build_up(player: Player):
	hide_corner_pop_ups()
	%Research_Pop_Up.populate_techs(player)

func show_research_tear_down():
	selected_combatant = null
	state = ENUMS.GAME_STATE.UNSET
	%Research_Pop_Up.visible = false

func show_empire_review_build_up():
	hide_corner_pop_ups()
	%Empire_Review_Pop_Up.initialize(me_player)

func perform_research(tech: ENUMS.TECH, is_from_ruins=false) -> bool:
	if not is_from_ruins:
		var err = rpc("synced_perform_research", tech, curr_player.player_name, is_from_ruins)
		if err: logger.log_rpc_error("synced_perform_research", err)
		curr_player.has_researched_today = true
		# Toggle to hide research
		show_research(null)
		_root.create_notification_broadcast("%s has researched %s." % \
			[Utils.enum_to_str(ENUMS.PLAYER_NAME,curr_player.player_name), 
			Utils.enum_to_str(ENUMS.TECH,tech).capitalize()])
	else:
		synced_perform_research(tech, curr_player.player_name, is_from_ruins)
		if _root.is_online_game and not _root.is_host:
			pass
		else:
			_root.create_notification_broadcast("%s has learned %s from a Ruin." % \
				[Utils.enum_to_str(ENUMS.PLAYER_NAME,curr_player.player_name), 
				Utils.enum_to_str(ENUMS.TECH,tech).capitalize()])
	return true

func show_spawns(toggle: bool) -> void:
	%Spawns.visible = toggle

const SPAWN_DEFAULT_SIZE : float = 1.0
const SPAWN_PREVIEW_SIZE : float = 1.5
func resize_spawns(new_size: float) -> void:
	for spawn : SpawnPoint in %Spawns.get_children():
		spawn.set_spawn_size(new_size)

@rpc("any_peer", "call_local")
func synced_perform_research(tech: ENUMS.TECH,
	player_name: ENUMS.PLAYER_NAME, is_from_ruins: bool) -> void:
	var args := {"tech": Utils.enum_to_str(ENUMS.TECH, tech), 
		"player_name": Utils.enum_to_str(ENUMS.PLAYER_NAME, player_name), 
		"is_from_ruins": var_to_str(is_from_ruins)}
	logger.log_rpc("synced_perform_research", args, self)
	TechTree.research_without_checks(tech, player_enum_to_player[player_name], not is_from_ruins)

# The purpose of this function is to sync with the current players view in
# an online game mode.
var camera_sync := ENUMS.CAMERA_SYNC.OFF
func toggle_camera_sync():
	if camera_sync in {ENUMS.CAMERA_SYNC.PARTIAL:1, ENUMS.CAMERA_SYNC.FULL:1}:
		camera_sync = ENUMS.CAMERA_SYNC.OFF
		%Camera2D.position = curr_player.selected_tile_pos_before_turn_end * ConstData.TILE_SIZE
		return
	if not _root.is_online_game: return
	if is_black_map_enabled or is_fog_of_war_enabled: 
		camera_sync = ENUMS.CAMERA_SYNC.PARTIAL
		curr_player.selected_tile_pos_before_turn_end = selected_tile_pos
		return
	camera_sync = ENUMS.CAMERA_SYNC.FULL
	curr_player.selected_tile_pos_before_turn_end = selected_tile_pos
	return

# Layer toggler
# Order is Unit -> Building -> Terrain
enum LAYER_ENUM {UNSET, TERRAIN, BUILDING, UNIT}
func get_curr_layer() -> LAYER_ENUM:
	if %Unit_Info.visible:
		return LAYER_ENUM.UNIT
	if %Building_Info.visible:
		return LAYER_ENUM.BUILDING
	if %Terrain_Info.visible:
		return LAYER_ENUM.TERRAIN
	return LAYER_ENUM.UNSET

func get_object_from_layer(layer: LAYER_ENUM) -> Object:
	match layer:
		LAYER_ENUM.UNIT:
			if not me_player.can_see_directly(selected_tile): return null
			if not selected_tile_pos in AUTO.vec_2_unit: return null
			var unit: Unit = AUTO.vec_2_unit[selected_tile_pos]
			return unit
		LAYER_ENUM.BUILDING:
			if not me_player.can_see_directly(selected_tile): return null
			if not selected_tile_pos in AUTO.vec_2_building: return null
			var building: Building = AUTO.vec_2_building[selected_tile_pos]
			return building
		LAYER_ENUM.TERRAIN:
			return selected_tile
		_:
			logger.log_error("get_object_from_layer", "Unimplemented layer enum: " + Utils.enum_to_str(LAYER_ENUM,layer))
			@warning_ignore("assert_always_false")
			assert(false)
			return null

func show_layer(layer: LAYER_ENUM) -> bool:
	var object = get_object_from_layer(layer)
	if object != null:
		object.show_info_in_corner_real()
		return true
	return false

func toggle_layer() -> void:
	match get_curr_layer():
		LAYER_ENUM.UNIT:
			if not show_layer(LAYER_ENUM.BUILDING):
				show_layer(LAYER_ENUM.TERRAIN)
		LAYER_ENUM.BUILDING:
			show_layer(LAYER_ENUM.TERRAIN)
		LAYER_ENUM.TERRAIN:
			if not show_layer(LAYER_ENUM.UNIT):
				if not show_layer(LAYER_ENUM.BUILDING):
					show_layer(LAYER_ENUM.TERRAIN)
		_:
			show_layer(LAYER_ENUM.TERRAIN)

@rpc("any_peer")
func emit_camera_pos(camera_pos: Vector2i) -> void:
	if camera_sync == ENUMS.CAMERA_SYNC.FULL:
		%Camera2D.position = camera_pos

func _input(event):
	if purpose != ENUMS.GAME_MANAGER_PURPOSE.STANDARD and \
		purpose != ENUMS.GAME_MANAGER_PURPOSE.MAP_EDITOR:
		return
	
	# Middle Mouse Scroll
	_mouse_motion(event)
	
	if event.is_action_released("Escape"):
		if selected_combatant != null:
			close_ui_actions()
		else:
			_on_press_escape()
		return
	
	# Zooming in and out
	if pop_up_handler.curr_pop_up == null:
		uiManager.handle_zoom(event, %Camera2D)
	
	if game_paused:
		return
	
	# Navigating possible actions on a unit.
	# Fail-safe for if someone tries to perform an InputEvent not related to the UI
	if state == ENUMS.GAME_STATE.SELECTING_ACTION:
		selected_combatant.get_menu_action_and_del(0)
		selected_combatant.C.perform_selected_action_string("cancel")
		return
	# You're not allowed to move the camera if it's synced and it's not your turn.
	if camera_sync == ENUMS.CAMERA_SYNC.FULL and not is_current_player(): 
		return
	# Selecting the location of the castle.
	if state == ENUMS.GAME_STATE.SELECTING_CASTLE_LOCATION:
		uiManager.handle_selecting_castle_location(event, selected_tile)
		return
	# Moving the selected tile.
	selected_tile_pos = UiManager.handle_arrow_keys_on_map(event, %Camera2D, selected_tile_pos)
	# Selecting the tile by pressing enter
	UiManager.handle_pressing_tile(event, selected_tile_pos)
	# Enabling rpc sync of the camera
	if is_current_player() and _root.is_online_game:
		var err = rpc("emit_camera_pos", %Camera2D.position)
		if err: logger.log_rpc_error("emit_camera_pos", err)

var last_wrap : Vector2 = Vector2.ZERO
func _mouse_motion(event: InputEvent) -> void:
	if not event is InputEventMouseMotion:
		return
	
	event = event as InputEventMouseMotion
	if event.button_mask != MOUSE_BUTTON_MASK_MIDDLE:
		return
	
	if last_wrap != Vector2.ZERO:
		last_wrap = Vector2.ZERO
		return
	
	var mouse_pos : Vector2 = get_viewport().get_mouse_position()
	if mouse_pos.x > get_viewport_rect().size.x:
		last_wrap = event.relative
		Input.warp_mouse(Vector2(0.0, mouse_pos.y))
	if mouse_pos.x < 0.0:
		last_wrap = event.relative
		Input.warp_mouse(Vector2(get_viewport_rect().size.x, mouse_pos.y))
	if mouse_pos.y > get_viewport_rect().size.y:
		last_wrap = event.relative
		Input.warp_mouse(Vector2(mouse_pos.y, 0.0))
	if mouse_pos.y < 0.0:
		last_wrap = event.relative
		Input.warp_mouse(Vector2(mouse_pos.x, get_viewport_rect().size.y))
	
	if last_wrap == Vector2.ZERO:
		%Camera2D.position -= event.relative
	
	# The camera can't go past the bounds of the map.
	%Camera2D.position.x = max(0, %Camera2D.position.x)
	%Camera2D.position.x = min(%Camera2D.position.x, map_size.x * 128)
	%Camera2D.position.y = max(0, %Camera2D.position.y)
	%Camera2D.position.y = min(%Camera2D.position.y, map_size.y * 128)

func is_current_player() -> bool:
	return _root.is_current_player(curr_player.player_name)

func to_json() -> Dictionary:
	var dict = {"map_name":map_name,
		"curr_player_name": Utils.enum_to_str(ENUMS.PLAYER_NAME, curr_player.player_name), 
		"is_black_map_enabled":is_black_map_enabled,
		"is_fog_of_war_enabled":is_fog_of_war_enabled,
		"are_civ_specials_enabled":are_civ_specials_enabled,
		"are_heros_enabled":are_heros_enabled,
		"are_random_events_enabled":are_random_events_enabled,
		"are_consumable_resources_enabled":are_consumable_resources_enabled,
		"are_turn_timers_enabled":are_turn_timers_enabled,
		"combatant_counter": AUTO.combatant_counter}
	dict["players"] = []
	for player in players:
		player = player as Player
		dict["players"].append(player.to_json())
	dict["players"].sort_custom(func(a:Dictionary, b:Dictionary): return a["name"] > b["name"])
	dict["resources"] = []
	for value in AUTO.vec_2_resource.values():
		dict["resources"].append(value.to_json())
	dict["resources"].sort_custom(func(a:Dictionary, b:Dictionary): return a["tile_pos"] > b["tile_pos"])
	dict["rng_seed"] = RANDOM.rng.seed
	dict["rng_state"] = RANDOM.rng.state
	return dict

func get_save_file_name(day: int) -> String:
	return SaveManager.get_save_file_name(day, save_dir, curr_player.player_name)

func hide_corner_pop_ups():
	%Unit_Info.visible = false
	%Ability_Info_Control.visible = false
	%Building_Info.visible = false
	%Terrain_Info.visible = false
	%Corner_Pop_Up.visible = false

var curr_toggled_unit: Unit
func toggle_through_units() -> void:
	var me_player_units = AUTO.get_all_units().filter(
		func(x): return x.P.player == me_player)
	var togglable_units = me_player_units
	# If you are the current player, you only want to see units that can still be moved
	# But if you are a specatator (ie, not your turn) you want to see all your units.
	if is_current_player():
		togglable_units = togglable_units.filter(func(x): return x.has_moved_this_turn == false)
	if len(togglable_units) == 0:
		return
	if curr_toggled_unit == null:
		curr_toggled_unit = togglable_units[0]
	else:
		var found_index = togglable_units.find(curr_toggled_unit)
		found_index = (found_index+1)%len(togglable_units)
		curr_toggled_unit = togglable_units[found_index]
	focus_onto_combatant(curr_toggled_unit.P)

func show_combatant_vision_range() -> void:
	var layer = get_curr_layer()
	if layer != LAYER_ENUM.BUILDING and layer != LAYER_ENUM.UNIT:
		return
	var unit_or_building = get_object_from_layer(layer)
	if unit_or_building == null:
		return
	var combatant = unit_or_building.P
	combatant.flash_reachable_tiles(ENUMS.BFS_COMBATANT_PROPERTY.SIGHT)

func focus_onto_combatant(combatant: Combatant) -> void:
	selected_tile_pos = combatant.tile_pos
	combatant.C.show_info_in_corner_real()
	%Camera2D.position = ConstData.TILE_SIZE * combatant.tile_pos

func show_visible_entities() -> void:
	if _root.is_online_game:
		me_player.show_visible_entities()
	else:
		curr_player.show_visible_entities()

# Banner shows the day count, current player, food gained, and gold gained.
const banner_timeout_duration := 3
func show_daily_banner() -> void:
	%Daily_Banner.visible = true
	%Daily_Label.text = "%s: Day %d" % \
		[Utils.enum_to_str(ENUMS.PLAYER_NAME,curr_player.player_name), curr_player.day_count]
	var eod_resources = curr_player.count_eod_resources()
	var food = eod_resources[0]
	var gold = eod_resources[1]
	%Income_Food.text = "+%d" % [food]
	%Income_Gold.text = "+%d" % [gold]
	var timer = get_tree().create_timer(banner_timeout_duration)
	timer.timeout.connect(func(): %Daily_Banner.visible = false)

var rpt_file: FileAccess
func continue_replay() -> void:
	rpt_file = ReplayManager.continue_replay(rpt_file, curr_player.day_count, save_dir, curr_player.player_name, logger, self)

var game_paused := false
func pause_game(toggle: bool) -> void:
	if _root.is_online_game:
		rpc("pause_game_real", toggle)
	else:
		pause_game_real(toggle)

@rpc("call_local")
func pause_game_real(toggle: bool) -> void:
	var display := lobby.player_enum_to_display.get(curr_player.player_name, null) as PlayerDisplay
	if not display:
		return
	
	game_paused = toggle
	display.pause_time(toggle)
	%Pause_Notif.visible = toggle
	%Pause_Button.text = "Pause Game" if not toggle else "Resume Game"
	%Pause_Button.release_focus()
	
	if selected_combatant:
		close_ui_actions()
