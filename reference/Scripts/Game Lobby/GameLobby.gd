class_name GameLobby
extends Node

var _root : Main = null

var lobby_players : Array[LobbyPlayer] = []
# Data Structure
# [Multiplayer Peer ID]: LobbyPlayer
var id_to_lobby_player := {}

func _init():
	ALL_PLAYERS = HashSet.neww(ENUMS.PLAYER_NAME.values())
	HashSet.remove(ALL_PLAYERS, ENUMS.PLAYER_NAME.UNSET)

const HOST_ID : int = 1
func _ready():
	reset_player_names()

signal player_name_set
@rpc("any_peer")
func set_player_name(new_player_name: ENUMS.PLAYER_NAME) -> void:
	_root.me.player_name = new_player_name

@rpc("any_peer")
func set_team_name(new_team_name: ENUMS.TEAM_NAME) -> void:
	_root.me.team_name = new_team_name

# This dictionary will only be filled on a host
var player_id_2_name = {}

var ALL_PLAYERS : Dictionary = {}
var available_player_names : Array = []
func reset_player_names() -> void:
	available_player_names = ALL_PLAYERS.keys()

func get_num_players() -> int:
	return len(ALL_PLAYERS) - len(available_player_names)

signal lobby_synced
func request_lobby_sync(asking: int) -> void:
	var err : Error = rpc_id(HOST_ID, "sync_lobby", asking)
	if err: printerr("Failed to sync lobby for id %d. RpcErr: %s" % [asking, err])

@rpc("any_peer")
func sync_lobby(asking: int) -> void:
	rpc_id(asking, "sync_my_lobby", to_json())

func to_json() -> Dictionary:
	var id_to_lobby_player_data : Dictionary = {}
	for id in id_to_lobby_player.keys():
		var player := id_to_lobby_player[id] as LobbyPlayer
		id_to_lobby_player_data[id] = player.to_data()
	
	return {
		"available_player_names": self.available_player_names,
		"id_to_lobby_player": id_to_lobby_player_data
	}

func from_json(json: Dictionary) -> void:
	# Array lose their casts when transported through RPCs
	available_player_names.assign(json["available_player_names"])
	var real_data : Dictionary = {}
	for key in json.id_to_lobby_player:
		real_data[key] = LobbyPlayer.from_data(json.id_to_lobby_player[key])
	
	lobby_players.assign(real_data.values())
	lobby_players.sort_custom(func(o1: LobbyPlayer, o2: LobbyPlayer):
		return o1.order < o2.order)

@rpc("authority")
func sync_my_lobby(lobby_data: Dictionary) -> void:
	from_json(lobby_data)
	refresh_lobby()
	
	lobby_synced.emit()
	
	if _root.game != null:
		_root.game.update_spawns()

# On online servers, the host will not call this function when a new player joins
# This is for the other peers so that they can refresh themselves
func refresh_lobby() -> void:
	id_to_lobby_player.clear()
	Utils.free_and_remove_children(_root.menu.get_node("%Players"))
	
	establish_propagations()
	if _root.is_online_game:
		for p in lobby_players:
			_create_visual(p.id, p, p.id == HOST_ID)
	else:
		lobby_players.clear()
		
		for i in range(ConstData.MAX_PLAYERS):
			var fake : LobbyPlayer = LobbyPlayer.new()
			fake.player_name = (i + 1) as ENUMS.PLAYER_NAME
			fake.order = i
			fake.player_spawn = i
			
			lobby_players.append(fake)
			_create_visual(i, fake, true)

# Sets the clients player name, from the list of available player names.
# This function is only callable on the host, since it is the central authority.
@rpc("any_peer")
func register_player(id, player_nickname: String = "") -> void:
	if not _root.is_host:
		request_lobby_sync(id)
		return
	
	assert(len(available_player_names)>0)
	var new_player_name : ENUMS.PLAYER_NAME = available_player_names.pop_front()
	
	player_id_2_name[id] = new_player_name
	
	# Don't call set_player_name as an RPC on the host, since that would result in you
	# calling an rpc on your self. Because register player is only callable on the host.
	if id == multiplayer.get_unique_id():
		print("Registering Myself: " + str(id))
		_root.me.player_name = new_player_name
		
		_root.create_notification_broadcast("New Lobby Created!")
		lobby_players.append(_root.me)
		_create_visual(id, _root.me, true)
		return
	
	var name_to_display : String = player_nickname \
		if not player_nickname.is_empty() and player_nickname != "UNSET" \
		else Utils.enum_to_str(ENUMS.PLAYER_NAME, new_player_name)
	
	_root.create_notification_broadcast(name_to_display + " has joined the Lobby!")
	
	var new_player : LobbyPlayer = LobbyPlayer.new()
	new_player.player_name = new_player_name
	new_player.player_nickname = player_nickname
	new_player.id = id
	new_player.order = lobby_players.size()
	
	print("Registering Player: " + str(id))
	var err = rpc_id(id, "set_player_name", new_player_name)
	if err:
		printerr("Failed to set the client's player name through rpc. RpcErr: %s" % [err])
	var _peer : ENetPacketPeer = peer.get_peer(id)
	if _peer:
		_peer.set_timeout(2, 30000, 60000)
	# Sync RNG seed
	_root.sync_rng_seed(RANDOM.rng.seed, RANDOM.rng.state)
	
	lobby_players.append(new_player)
	_create_visual(id, new_player, false)
	rpc("sync_player_registered")
	_root.game.update_spawns()

var peer: ENetMultiplayerPeer
const SERVER_PORT = 9658
const LOCAL_HOST = "127.0.0.1"
# Create a server and set the network peer to the peer you created
func host():
	reset_player_names()
	
	if peer != null:
		peer.close()
		peer = null
	
	peer = ENetMultiplayerPeer.new()
	var err = peer.create_server(SERVER_PORT, ConstData.MAX_PLAYERS)
	if err: printerr("Failed to create create server: " + str(err))
	
	multiplayer.multiplayer_peer = peer
	_root.is_host = true
	_root.me.reset()
	_root.me.id = HOST_ID
	
	lobby_players.clear()
	id_to_lobby_player.clear()
	Utils.free_and_remove_children(_root.menu.get_node("%Players"))
	
	# Adding yourself to the list of players
	RANDOM.rng.randomize()
	register_player(multiplayer.get_unique_id(), _root.me.player_nickname)

signal connection_successful
func guest(server_IP: String):
	reset_player_names()
	
	USER_DATA.set_property(USER_DATA.SECTION_MULTIPLAYER, \
		USER_DATA.KEY_IP,
		server_IP)
	
	# Default of 127.0.0.1
	if server_IP == "" or server_IP == "localhost":
		server_IP = LOCAL_HOST
	# Create a client and set the network peer to the peer you created
	if peer != null:
		peer.close()
		peer = null
	
	peer = ENetMultiplayerPeer.new()
	var err = peer.create_client(server_IP, SERVER_PORT)
	if err: 
		printerr("Failed to create client: " + str(err))
		peer.close()
		peer = null
		return
	
	_root.is_host = false
	multiplayer.multiplayer_peer = peer
	
	await multiplayer.connected_to_server
	
	var my_id : int = multiplayer.get_unique_id()
	_root.me.reset()
	_root.me.id = my_id
	_root.is_online_game = true
	
	Utils.disconnect_signal(self, lobby_synced)
	lobby_synced.connect(on_connection_success, CONNECT_ONE_SHOT)
	
	err = rpc_id(HOST_ID, "register_player", multiplayer.get_unique_id(), _root.me.get_nickname())
	if err:
		printerr("Failed to register_player through rpc. RpcErr: %s" % [err])

func on_connection_success() -> void:
	connection_successful.emit()

# Checked so that the _root.me is updated if your data changes
func same_player(their_id: int) -> bool:
	return multiplayer.get_unique_id() == their_id

@rpc("call_local")
func sync_player_registered() -> void:
	if multiplayer.get_unique_id() == HOST_ID:
		return
	
	request_lobby_sync(peer.get_unique_id())

func on_peer_disconnected(id: int):
	print("PEER HAS DISCONNECTED")
	_root.create_notification_real("A player has disconnected")
	if _root.has_game_started:
		_root.create_notification_real("Ending the game.")
		_root.hard_reboot()
	else:
		var disconnected_player_name = player_id_2_name.get(id)
		var found = player_id_2_name.erase(id)
		
		if not found: 
			printerr("Key not found in player_id_2_name: " + str(id))
		if disconnected_player_name: 
			available_player_names.push_front(disconnected_player_name)
			
			var player := id_to_lobby_player[id] as LobbyPlayer
			player.visual.queue_free()
			player.visual = null
			
			lobby_players.erase(player)
			player = null
		else:
			printerr("Could not find the player that disconnected!")

# This is done in the MainMenu
const UI_LOBBY_VISUAL : PackedScene = preload("res://Scenes/UI/Lobby_LobbyPlayer.tscn")
@rpc("any_peer")
func _create_visual(id: int, player: LobbyPlayer, is_host: bool = false) -> void:
	if not player:
		return
	
	if _root.is_online_game:
		for p : LobbyPlayer in lobby_players:
			if p == player:
				continue
			
			if p.player_nickname == player.player_nickname:
				# Avoid confusion in the lobby when people with the name name join.
				player.player_nickname += "[" + str(lobby_players.find(player)) + "]"
				break
	
	var visual : LobbyVisual = UI_LOBBY_VISUAL.instantiate() as LobbyVisual
	player.visual = visual
	_root.menu.get_node("%Players").add_child(visual)
	
	visual.set_host(is_host)
	visual.lock_order(_root.is_online_game and not _root.is_host)
	
	visual.set_player_name(player.get_nickname())
	
	visual.get_node("%Team").clear()
	visual.get_node("%Civ").clear()
	visual.get_node("%Color").clear()
	visual.get_node("%Spawn").clear()
	visual.get_node("%Order").clear()
	
	if _root.is_online_game:
		var is_me : bool = id == multiplayer.get_unique_id()
		visual.set_you(is_me)
		visual.lock_settings(not is_me)
	else:
		visual.get_node("%Ready_Button").disabled = false
	
	visual.set_ready(player.ready)
	
	var team_names : Array = Utils.erase(ENUMS.TEAM_NAME.keys(), "UNSET") \
		.map(func(x: String): return x.capitalize())
	for team_name : String in team_names:
		visual.get_node("%Team").add_item(team_name)
	
	# -1 because of ENUMS.TEAM_NAME.UNSET
	visual.get_node("%Team").select(player.team_name - 1)
	
	var civ_names : Array = Utils.erase(ENUMS.CIV.keys(), "UNSET") \
		.map(func(x: String): return x.capitalize())
	for civ_name : String in civ_names:
		visual.get_node("%Civ").add_item(civ_name)
	
	# -1 because of ENUMS.CIV.UNSET
	visual.get_node("%Civ").select(player.civ_name - 1)
	
	# -1 because UNSET isn't playable team.
	# However, this is just to get how many possible teams there are.
	for i in range(ConstData.MAX_TEAMS):
		visual.get_node("%Spawn").add_item(str(i + 1))
	
	visual.get_node("%Spawn").select(player.player_spawn)
	
	# -1 because UNSET isn't playable team.
	# However, this is just to get how many possible teams there are.
	for i in range(ConstData.MAX_TEAMS):
		visual.get_node("%Order").add_item(Utils.get_ordinal(i + 1))
	
	visual.get_node("%Order").select(player.order)
	
	var color_names : Array = ENUMS.TEAM_COLOR.keys() \
		.map(func(x: String): return x.capitalize())
	for color_name : String in color_names:
		visual.get_node("%Color").add_item(color_name)
	
	visual.get_node("%Color").select(player.color)
	
	visual.get_node("%Team").item_selected.connect(func(idx: int):
		team_propagate.emit(id, idx))
	
	visual.get_node("%Color").item_selected.connect(func(idx: int):
		color_propagate.emit(id, idx))
	
	visual.get_node("%Civ").item_selected.connect(func(idx: int):
		civ_propagate.emit(id, idx))
	
	visual.get_node("%Spawn").item_selected.connect(func(idx: int):
		spawn_propagate.emit(id, idx))
	
	visual.get_node("%Order").item_selected.connect(func(idx: int):
		order_propagate.emit(id, idx))
	
	visual.get_node("%Ready_Button").toggled.connect(func(toggle: bool):
		ready_propagate.emit(id, toggle))
	
	id_to_lobby_player[id] = player

func establish_propagations() -> void:
	Utils.disconnect_signals(self, PROPAGATION_LIST)
	
	if _root.is_online_game:
		team_propagate.connect(func(player_id: int, new_team: ENUMS.TEAM_NAME):
			rpc("team_propagate_rpc", player_id, new_team))
		color_propagate.connect(func(player_id: int, new_color: ENUMS.TEAM_COLOR):
			rpc("color_propagate_rpc", player_id, new_color))
		civ_propagate.connect(func(player_id: int, new_civ: ENUMS.CIV):
			rpc("civ_propagate_rpc", player_id, new_civ))
		ready_propagate.connect(func(player_id: int, is_ready: bool):
			rpc("ready_propagate_rpc", player_id, is_ready))
		order_propagate.connect(func(player_id: int, new_order: int):
			rpc("order_propagate_rpc", player_id, new_order))
		spawn_propagate.connect(func(player_id: int, new_spawn: int):
			rpc("spawn_propagate_rpc", player_id, new_spawn))
	else:
		team_propagate.connect(_team_changed)
		color_propagate.connect(_color_changed)
		civ_propagate.connect(_civ_changed)
		ready_propagate.connect(_ready_changed)
		order_propagate.connect(_order_changed)
		spawn_propagate.connect(_spawn_changed)

### Propagation
# Similar to the RPC -> Real method, Propogation is the reverse of that.
# It makes use of signals easily available to local clients while having an rpc
# that can be used to call that same signal.
# You change the connection of the propogation function if you are online, otherwise
# you connect to the actual function itself
signal team_propagate(player_id: int, new_team: ENUMS.TEAM_NAME)
signal color_propagate(player_id: int, new_color: ENUMS.TEAM_COLOR)
signal order_propagate(player_id: int, new_order: int)
signal civ_propagate(player_id: int, new_civ: ENUMS.CIV)
signal ready_propagate(player_id: int, ready: bool)
signal spawn_propagate(player_id: int, spawn: int)
var PROPAGATION_LIST : Array[Signal] = [team_propagate, color_propagate, order_propagate, \
	civ_propagate, ready_propagate, spawn_propagate]

@rpc("call_local", "any_peer")
func team_propagate_rpc(player_id: int, new_team: ENUMS.TEAM_NAME) -> void:
	_team_changed(player_id, new_team)

@rpc("call_local", "any_peer")
func color_propagate_rpc(player_id: int, new_color: ENUMS.TEAM_COLOR) -> void:
	_color_changed(player_id, new_color)

@rpc("call_local", "any_peer")
func order_propagate_rpc(player_id: int, new_order: int) -> void:
	_order_changed(player_id, new_order)

@rpc("call_local", "any_peer")
func civ_propagate_rpc(player_id: int, new_civ: ENUMS.CIV) -> void:
	_civ_changed(player_id, new_civ)

@rpc("call_local", "any_peer")
func ready_propagate_rpc(player_id: int, is_ready: bool) -> void:
	_ready_changed(player_id, is_ready)

@rpc("call_local", "any_peer")
func spawn_propagate_rpc(player_id: int, spawn: int) -> void:
	_spawn_changed(player_id, spawn)

func _team_changed(player_id: int, new_team: ENUMS.TEAM_NAME) -> void:
	var player := id_to_lobby_player[player_id] as LobbyPlayer
	
	# Add 1 because the dropdowns don't include the ENUMS.TEAM_NAME.UNSET
	player.team_name = (new_team + 1) as ENUMS.TEAM_NAME
	if same_player(player_id):
		_root.me.team_name = player.team_name
	
	_root.game.update_spawn_combatants()

func _color_changed(player_id: int, new_color: ENUMS.TEAM_COLOR) -> void:
	var player := id_to_lobby_player[player_id] as LobbyPlayer
	
	player.color = new_color
	
	_root.game.update_spawn_combatants()

func _order_changed(player_id: int, new_order: int) -> void:
	var player := id_to_lobby_player[player_id] as LobbyPlayer
	
	player.order = new_order

func _civ_changed(player_id: int, new_civ: ENUMS.CIV) -> void:
	var player := id_to_lobby_player[player_id] as LobbyPlayer
	
	# Add 1 because the dropdowns don't include the ENUMS.CIV.UNSET
	player.civ_name = (new_civ + 1) as ENUMS.CIV
	
	_root.game.update_spawn_combatants()
	_root.game.update_spawns()

func _ready_changed(player_id: int, is_ready: bool) -> void:
	var player := id_to_lobby_player[player_id] as LobbyPlayer
	player.ready = is_ready
	_root.game.update_spawns()

func _spawn_changed(player_id: int, spawn: int) -> void:
	var player := id_to_lobby_player[player_id] as LobbyPlayer
	
	player.player_spawn = spawn
	
	_root.game.update_spawn_combatants()
	_root.game.update_spawns()

var _gm : GameManager = null
func setup_game(gm: GameManager) -> void:
	_gm = gm
	setup_players()

# Sorted by ordering of the players
var _sorted_players := []
var _turn_index := -1
# Dictionary of the player enums to the Player Displays
var player_enum_to_display := {}
const UI_PLAYER_DISPLAY : PackedScene = preload("res://Scenes/Game UI/UI_Player_Display.tscn")
func setup_players() -> void:
	var player_display := _gm.get_node("%Player_Display") as Control
	
	for node in player_display.get_children():
		node.queue_free()
		node = null
	
	_sorted_players = _gm.players.duplicate()
	_sorted_players.sort_custom(func(o1: Player, o2: Player): \
		return o1.order < o2.order)
	
	# Erase the unset player
	_sorted_players.erase(_gm.player_enum_to_player[ENUMS.PLAYER_NAME.UNSET])
	
	for player : Player in _sorted_players:
		var display : PlayerDisplay = UI_PLAYER_DISPLAY.instantiate() as PlayerDisplay
		display._gm = _gm
		var player_name := Utils.enum_to_str(ENUMS.PLAYER_NAME, player.player_name).capitalize()
		
		# The (You) tag shouldn't show up in local games
		var is_me := _gm._root.is_online_game \
			and player.player_name == _gm.me_player.player_name
		
		var lobby_player : LobbyPlayer = null
		for p in lobby_players:
			if p.player_name == player.player_name:
				lobby_player = p
		
		display.set_player(player)
		display.setup(lobby_player, is_me)
		display.show_timer(false)
		
		player_enum_to_display[player.player_name] = display
		player_display.add_child(display)
		display.name = player_name
		
		if player.player_name == _gm.curr_player.player_name:
			display.set_pressed_no_signal(true)
			display.show_timer(true)
	
	_sorted_players = _sorted_players.map(func(x: Player): \
		return x.player_name)
	
	_turn_index = _sorted_players.find(_gm.curr_player.player_name)
	# The first player should always be found
	assert(_turn_index != -1)

func switch_to_next_player() -> void:
	_turn_index += 1
	if _turn_index > _sorted_players.size() - 1:
		_turn_index = 0
	
	var next_name : ENUMS.PLAYER_NAME = _sorted_players[_turn_index]
	_gm.curr_player = _gm.player_enum_to_player[next_name]
	
	for display : PlayerDisplay in player_enum_to_display.values():
		display.set_pressed_no_signal(false)
		
		if _gm.are_turn_timers_enabled:
			display.pause_time(true)
			display.show_timer(false)
	
	var display := player_enum_to_display.get(next_name) as PlayerDisplay
	if display != null:
		display.set_pressed_no_signal(true)
		
		if _gm.are_turn_timers_enabled:
			display.start_time()
			display.show_timer(true)
