class_name MainMenu
extends Control

var _root : Main = null
func _ready() -> void:
	_root = get_tree().get_root().get_node("Main") as Main
	
	_back_to_menu()
	%Sprite_Left.play("Idle")
	%Sprite_Right.play("Idle")

# Called when you go back from a lobby.
# Initiated by Back or Back To Menu Buttons
func _back_to_menu() -> void:
	var lobby : GameLobby = _root.lobby
	if lobby != null and lobby.peer != null:
		lobby.peer.disconnect_peer(_root.me.id)
		lobby.peer = null
	
	_on_navigate_game_main()
	self.visible = true

func _on_enter_game() -> void:
	self.visible = false

func _hide_all() -> void:
	%Characters.visible = false
	%Navigation_Main.visible = false
	%Navigation_Online.visible = false
	%Navigation_Join.visible = false
	%Navigation_Lobby.visible = false
	%Navigation_Load.visible = false
	%Nickname_Control.visible = false
	%Blur.visible = false
	%Title_Text.visible = false

func _on_navigate_game_main() -> void:
	_hide_all()
	
	%Characters.visible = true
	%Navigation_Main.visible = true
	%Nickname_Control.visible = true
	%Title_Text.visible = true
	_root.is_online_game = false
	_root.is_host = false

func _on_navigate_game_online() -> void:
	_hide_all()
	
	%Characters.visible = true
	%Navigation_Online.visible = true
	%Nickname_Control.visible = true
	%Title_Text.visible = true

func _on_navigate_game_host() -> void:
	_root.is_online_game = true
	_root.is_host = true
	
	_root.lobby.refresh_lobby()
	
	_root.lobby.host()
	_on_navigate_game_lobby()

# Called when you a Joining an Online Game and you need to type the IP
func _on_navigate_game_join() -> void:
	_hide_all()
	
	%Characters.visible = true
	%Navigation_Join.visible = true
	%IP_Address.text = USER_DATA.get_property(USER_DATA.SECTION_MULTIPLAYER, \
		USER_DATA.KEY_IP,
		"")
	%Navigation_Join_Connect.disabled = false
	%Nickname_Control.visible = true

func _input(event: InputEvent) -> void:
	if not visible:
		return
	
	if not event is InputEventKey:
		return
	
	event = event as InputEventKey
	if event.keycode == KEY_ENTER and \
		event.is_released() and \
		%Navigation_Join.visible \
		and not %Navigation_Join_Connect.disabled:
		_on_connect_ip()

func _on_ip_changed(new_text: String) -> void:
	var caret : int = %IP_Address.caret_column
	%IP_Address.text = new_text \
		.replace("\n", "") \
		.replace(" ", "")
	%IP_Address.caret_column = caret

func _on_connect_ip() -> void:
	var server_IP = %IP_Address.get_text()
	%Navigation_Join_Connect.disabled = true
	
	var lobby : GameLobby = _root.lobby
	# Disconnect any connection signals before hand
	Utils.disconnect_all(self)
	
	lobby.connection_successful.connect(on_connection_successful, CONNECT_ONE_SHOT)
	lobby.guest(server_IP)

	if _root.lobby.peer == null:
		%Navigation_Join_Connect.disabled = false
		return

func on_connection_successful() -> void:
	_root.is_online_game = true
	_root.is_host = false
	_on_navigate_game_lobby()

# Called regardless of if Local or Online Game
func _on_navigate_game_lobby() -> void:
	_hide_all()
	
	%Navigation_Lobby.visible = true
	%Blur.visible = true
	%Navigation_Lobby._on_navigate()

# Called when loading a saved game
func _on_navigate_game_load() -> void:
	_hide_all()
	
	%Navigation_Load.visible = true
	%Blur.visible = true
	%Navigation_Load._on_navigate()
