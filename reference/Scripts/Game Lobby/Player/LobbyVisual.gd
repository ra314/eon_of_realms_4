# The visual node that displays the lobby player's settings on the Lobby Screen
class_name LobbyVisual
extends Control

var player : LobbyPlayer = null

const ICON_HOST : Texture2D = preload("res://Assets/Other/UI_Utility_Host.png")
const ICON_GUEST : Texture2D = preload("res://Assets/Other/UI_Utility_Player.png")
const ICON_AI : Texture2D = preload("res://Assets/Other/UI_Utility_AI.png")
func set_host(toggle: bool) -> void:
	%Status.texture = ICON_HOST if toggle else ICON_GUEST

func set_player_name(new_name: String) -> void:
	%Name.text = new_name

func set_team(new_team: ENUMS.TEAM_NAME) -> void:
	# -1 because of UNSET
	%Team.selected = new_team - 1

func set_color(new_color: ENUMS.TEAM_COLOR) -> void:
	%Color.selected = new_color

func set_civ(new_civ: ENUMS.CIV) -> void:
	# -1 because of UNSET
	%Civ.selected = new_civ - 1

func set_spawn(new_spawn: int) -> void:
	%Spawn.selected = new_spawn

func set_order(new_order: int) -> void:
	%Order.selected = new_order

func set_you(toggle: bool) -> void:
	%You.visible = toggle

const COLOR_READY_NOT : Color = Color.BROWN
const COLOR_READY : Color = Color.SEA_GREEN
const TEXTURE_READY : Texture2D = preload("res://Assets/Other/UI_Utility_Ready.png")
const TEXTURE_READY_NOT : Texture2D = preload("res://Assets/Other/UI_Utility_Wait.png")
func set_ready(toggle: bool) -> void:
	%Ready_Button.set_pressed_no_signal(toggle)
	%Ready.texture = TEXTURE_READY if toggle else TEXTURE_READY_NOT
	%Ready.self_modulate = COLOR_READY if toggle else COLOR_READY_NOT

func is_ready() -> bool:
	return %Ready_Button.button_pressed

# Enables/Disables the ability to move your node and change the order of players
# Disabled for clients
func lock_order(toggle: bool) -> void:
	%Order.disabled = toggle

const COLOR_DISABLED : Color = Color.DARK_RED
func lock_settings(toggle: bool) -> void:
	%Team.disabled = toggle
	%Civ.disabled = toggle
	%Color.disabled = toggle
	%Ready_Button.disabled = toggle
	%Spawn.disabled = toggle

func lock_up(toggle: bool) -> void:
	%Move_Up.disabled = toggle

func lock_down(toggle: bool) -> void:
	%Move_Down.disabled = toggle
