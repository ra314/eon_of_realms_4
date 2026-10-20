class_name Main
extends Node

var menu : MainMenu = null
var scene_manager : SceneManager = SceneManager.new(self)

var lobby : GameLobby = null
var me : LobbyPlayer = LobbyPlayer.new()

const DEFAULT_FONT_SIZE := 40
var is_online_game := false
var load_game := false
var has_game_started: bool = false
var is_host: bool = false

const is_map_editor := false

func _ready():
	menu = %Main_Menu as MainMenu
	menu._back_to_menu()
	
	lobby = %Lobby as GameLobby
	lobby._root = self
	
	me.player_nickname = USER_DATA.get_property(USER_DATA.SECTION_MULTIPLAYER, \
		USER_DATA.KEY_NICKNAME,
		"")
	
	menu.get_node("%Nickname").text = me.player_nickname
	menu.get_node("%Nickname").text_submitted.connect(func(nickname: String):
		me.player_nickname = nickname
		USER_DATA.set_property(USER_DATA.SECTION_MULTIPLAYER, \
			USER_DATA.KEY_NICKNAME,
			nickname))
	
	# The event that triggers when a player connects to this instance of the game
	var err = multiplayer.connection_failed.connect(hard_reboot)
	if err: printerr("Failed to create connection: " + str(err))
	err = multiplayer.peer_disconnected.connect(lobby.on_peer_disconnected)
	if err: printerr("Failed to create connection: " + str(err))
	err = multiplayer.server_disconnected.connect(hard_reboot)
	if err: printerr("Failed to create connection: " + str(err))
	
	# Getting into the map editor only works on Main V1
	# Main V2 does not support scene transitions because it keeps the
	# Main Menu and the sub menus loaded
	if has_node("Container"):
		var scene
		if is_map_editor:
			scene = scene_manager._load_scene("Map Editor")
		else:
			scene = scene_manager._load_scene("UI/Local Online")
		scene_manager._replace_scene(scene)

var game : GameManager = null
# Send the player to the first relevant UI menu and nuke game data
func hard_reboot():
	menu._back_to_menu()
	if game:
		game.queue_free()
		game = null
	
	if lobby.peer != null:
		lobby.peer.disconnect_peer(me.id)
		lobby.peer = null
	
	lobby.refresh_lobby()

func is_current_player(curr_player_name: ENUMS.PLAYER_NAME) -> bool:
	if not is_online_game:
		return true
	return me.player_name == curr_player_name

func sync_rng_seed(_seed: int, _state: int) -> void:
	var err = RANDOM.rpc("set_seed", _seed, _state)
	if err:
		printerr("Failed to sync rng seed. RpcErr: %s" % [err])

static func create_option_menu(text_options: Array, font_size: int = DEFAULT_FONT_SIZE) -> OptionButton:
	var option_menu = OptionButton.new()
	option_menu.add_theme_font_size_override("font_size", font_size)
	for text_option in text_options:
		option_menu.add_item(text_option)
	return option_menu

func create_notification_broadcast(notification_str):
	if is_online_game:
		var err = rpc("create_notification_real", notification_str)
		if err:
			printerr("Failed to create notification. RpcErr: %s" % [err])
			# If the string is null, make sure to #str() that value
			print("Failed Notification: " + str(notification_str))
	else:
		create_notification_real(notification_str)

@rpc("any_peer", "call_local")
func create_notification_real(notification_str, duration=3):
	%Notifications.create_notification_real(notification_str, duration)
