# The data that a multiplayer user has on the lobby.
class_name LobbyPlayer
extends RefCounted

var visual : LobbyVisual = null

var player_name := ENUMS.PLAYER_NAME.ALPHA
var team_name := ENUMS.TEAM_NAME.TEAM_1 :
	set(new_team):
		team_name = new_team
		
		if visual != null:
			visual.set_team(new_team)

var civ_name := ENUMS.CIV.BRITON :
	set(new_civ):
		civ_name = new_civ
		
		if visual != null:
			visual.set_civ(new_civ)

var color := ENUMS.TEAM_COLOR.RED :
	set(new_color):
		color = new_color
		
		if visual != null:
			visual.set_color(new_color)

var ready := false :
	set(toggle):
		ready = toggle
		
		if visual != null:
			visual.set_ready(toggle)

var player_nickname := "" :
	set(nickname):
		player_nickname = nickname
		# Is null when called outside like Main.gd
		if visual != null:
			visual.set_player_name(get_nickname())

# Dictates which spawn position the player will take when the map loads.
var player_spawn := 0 :
	set(spawn):
		player_spawn = spawn
		# Is null when called outside like Main.gd
		if visual != null:
			visual.set_spawn(spawn)

var order := 0 :
	set(o):
		order = o
		# Is null when called outside like Main.gd
		if visual != null:
			visual.set_order(o)

var id := -1

func get_nickname() -> String:
	if player_nickname.is_empty():
		return Utils.enum_to_str(ENUMS.PLAYER_NAME, player_name).capitalize()
	return	player_nickname

func reset() -> void:
	player_name = ENUMS.PLAYER_NAME.ALPHA
	team_name = ENUMS.TEAM_NAME.TEAM_1
	civ_name = ENUMS.CIV.BRITON
	color = ENUMS.TEAM_COLOR.RED
	order = 0
	player_spawn = 0
	id = GameLobby.HOST_ID

	ready = false

static func from_data(json: Dictionary) -> LobbyPlayer:
	var player : LobbyPlayer = LobbyPlayer.new()
	player.player_name = json.player_name
	player.team_name = json.team_name
	player.civ_name = json.civ_name
	player.color = json.color
	player.player_nickname = json.player_nickname
	player.id = json.id
	player.ready = json.ready
	player.order = json.order
	player.player_spawn = json.player_spawn
	
	return player

func to_data() -> Dictionary:
	return {"player_name": player_name,
		"team_name": team_name,
		"civ_name": civ_name,
		"color": color,
		"ready": ready,
		"player_nickname": player_nickname,
		"id": id,
		"order": order,
		"player_spawn": player_spawn,
	}

func to_mapping_struct() -> PlayerUIMappingStruct:
	return PlayerUIMappingStruct.init(player_name, team_name, civ_name, order + 1, \
		ready, color, player_spawn)
