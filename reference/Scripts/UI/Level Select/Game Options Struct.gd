class_name GameOptionsStruct

var blackmap: bool
var fog_of_war: bool
var civ_specials: bool
var heros: bool
var random_events: bool
var consumable_resources: bool
var turn_timers: bool
var replay_mode: bool
var map_name: String
var age: ENUMS.AGE

static func init(_blackmap: bool, _fog_of_war: bool, _civ_specials: bool, _heros: bool, _random_events: bool, _consumable_resources: bool, _turn_timers: bool, _replay_mode: bool, _map_name: String, _age: ENUMS.AGE) -> GameOptionsStruct:
	return GameOptionsStruct.new().initt(_blackmap, _fog_of_war, _civ_specials, _heros, _random_events, _consumable_resources, _turn_timers, _replay_mode, _map_name, _age)

func initt(_blackmap: bool, _fog_of_war: bool, _civ_specials: bool, _heros: bool, _random_events: bool, _consumable_resources: bool, _turn_timers: bool, _replay_mode: bool, _map_name: String, _age: ENUMS.AGE) -> GameOptionsStruct:
	blackmap = _blackmap
	fog_of_war = _fog_of_war
	civ_specials = _civ_specials
	heros = _heros
	random_events = _random_events
	consumable_resources = _consumable_resources
	turn_timers = _turn_timers
	replay_mode = _replay_mode
	map_name = _map_name
	age = _age
	return self

func gett(property_name: String) -> Variant:
	match property_name:
		"blackmap":
			return blackmap
		"fog_of_war":
			return fog_of_war
		"civ_specials":
			return civ_specials
		"heros":
			return heros
		"random_events":
			return random_events
		"consumable_resources":
			return consumable_resources
		"turn_timers":
			return turn_timers
		"replay_mode":
			return replay_mode
		_:
			printerr("Unknown property name: %s" % property_name)
			assert(false)
			return null

func sett(property_name: String, value: Variant) -> void:
	match property_name:
		"blackmap":
			blackmap = value
		"fog_of_war":
			fog_of_war = value
		"civ_specials":
			civ_specials = value
		"heros":
			heros = value
		"random_events":
			random_events = value
		"consumable_resources":
			consumable_resources = value
		"turn_timers":
			turn_timers = value
		"replay_mode":
			replay_mode = value
		_:
			printerr("Unknown property name: %s" % property_name)
			assert(false)

func to_json() -> Dictionary:
	var json_data = {
		"blackmap": blackmap,
		"fog_of_war": fog_of_war,
		"civ_specials": civ_specials,
		"heros": heros,
		"random_events": random_events,
		"consumable_resources": consumable_resources,
		"turn_timers": turn_timers,
		"replay_mode": replay_mode,
		"map_name": map_name,
		"age": age
	}
	return json_data

static func from_json(json_data: Dictionary) -> GameOptionsStruct:
	return GameOptionsStruct.init(
		json_data.get("blackmap", false),
		json_data.get("fog_of_war", false),
		json_data.get("civ_specials", false),
		json_data.get("heros", false),
		json_data.get("random_events", false),
		json_data.get("consumable_resources", false),
		json_data.get("turn_timers", false),
		json_data.get("replay_mode", false),
		json_data.get("map_name", ""),
		json_data.get("age", ENUMS.AGE.UNSET)
	)
