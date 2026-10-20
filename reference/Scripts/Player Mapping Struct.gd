class_name PlayerUIMappingStruct

var player : ENUMS.PLAYER_NAME
var team : ENUMS.TEAM_NAME
var civ : ENUMS.CIV
var color  : ENUMS.TEAM_COLOR
var ordering : int
var playing : bool
var spawn : int

static func init(_player: ENUMS.PLAYER_NAME, _team: ENUMS.TEAM_NAME, _civ: ENUMS.CIV, _ordering: int, _playing: bool, _color: ENUMS.TEAM_COLOR, _spawn: int) -> PlayerUIMappingStruct:
	return PlayerUIMappingStruct.new().initt(_player, _team, _civ, _ordering, _playing, _color, _spawn)

func initt(_player: ENUMS.PLAYER_NAME, _team: ENUMS.TEAM_NAME, _civ: ENUMS.CIV, _ordering: int, _playing: bool, _color: ENUMS.TEAM_COLOR, _spawn: int) -> PlayerUIMappingStruct:
	player = _player
	team = _team
	civ = _civ
	ordering = _ordering
	playing = _playing
	color = _color
	spawn = _spawn
	return self

func to_json() -> Dictionary:
	return {"player": player, "team": team, "civ": civ, "ordering": ordering, "playing": playing, "color": color, "spawn": spawn}

static func from_json(j: Dictionary) -> PlayerUIMappingStruct:
	return init(j["player"], j["team"], j["civ"], j["ordering"], j["playing"], j["color"], j["spawn"])
