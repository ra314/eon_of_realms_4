extends Node
class_name Logger
var logs : Array[String] = []
var gm: GameManager

func init(_gm: GameManager) -> Logger:
	gm = _gm
	return self

func object_to_class_deets(caller: Variant) -> Dictionary:
	if caller is Unit:
		caller = caller as Unit
		return {"type": "Unit", "key": caller.P.name, "details": caller.P}
	elif caller is Villager:
		caller = caller as Villager
		return {"type": "Villager", "key": caller.u.P.name, "details": caller.u.P}
	elif caller is Monk:
		caller = caller as Monk
		return {"type": "Monk", "key": caller.u.P.name, "details": caller.u.P}
	elif caller is Hero:
		caller = caller as Hero
		return {"type": "Hero", "key": caller.u.P.name, "details": caller.u.P}
	
	elif caller is Building:
		caller = caller as Building
		return {"type": "Building", "key": caller.P.name, "details": caller.P}
	elif caller is Castle:
		caller = caller as Castle
		return {"type": "Castle", "key": caller.b.P.name, "details": caller.b.P}
	elif caller is Church:
		caller = caller as Church
		return {"type": "Church", "key": caller.b.P.name, "details": caller.b.P}
	elif caller is Market:
		caller = caller as Market
		return {"type": "Market", "key": caller.b.P.name, "details": caller.b.P}
	elif caller is Mill:
		caller = caller as Mill
		return {"type": "Mill", "key": caller.b.P.name, "details": caller.b.P}
	elif caller is TownCenter:
		caller = caller as TownCenter
		return {"type": "TownCenter", "key": caller.b.P.name, "details": caller.b.P}
	
	elif caller is Combatant:
		caller = caller as Combatant
		return {"type": "Combatant", "key": caller.name, "details": caller}
	elif caller is Player:
		caller = caller as Player
		return {"type": "Player", "key": caller.name}
	elif caller is GameManager:
		return {"type": "GameManager"}
	printerr("Unsupported object provided to object_to_class_name")
	assert(false)
	return {}

func log_rpc(method: String, args: Dictionary, caller: Variant) -> void:
	var json_dict := {"method": method}
	json_dict["args"] = args
	json_dict.merge(object_to_class_deets(caller))
	@warning_ignore("narrowing_conversion")
	var converted_time := Time.get_time_string_from_unix_time(Time.get_unix_time_from_system())
	var player_name = Utils.enum_to_str(ENUMS.PLAYER_NAME, gm.curr_player.player_name)
	json_dict["time"] = converted_time
	json_dict["player_name"] = player_name
	logs.append(JSON.stringify(json_dict))

# Error Format
# RPC Failed! Error: 
func log_rpc_error(method: String, err: int) -> void:
	var output = "WARNING: rpc %s failed! Error: %s" % [method, error_string(err)]
	printerr(output)
	logs.append(output)

func log_error(method: String, message: String) -> void:
	var output = "WARNING: method %s failed! Error: %s" % [method, message]
	printerr(output)
	logs.append(output)

func log_info(deets: String) -> void:
	logs.append("INFO: " + deets)
	print(deets)

func dump(save_file_name: String) -> void:
	var file = FileAccess.open(save_file_name+".rpt", FileAccess.WRITE)
	file.store_string("\n".join(logs))
	logs = []

static func parse_rpc_args(method: String, args: Dictionary) -> Dictionary:
	args = args.duplicate()
	if method in HashSet.neww(["done_real", "demolish_building_real", 
		"finish_building_real", "repair_building_real", "monk_heal_real", 
		"monk_convert_real", "capture_relic", "donate_relic", "age_up_real",
		"show_info_in_corner_real", "hide_attack_panel", "end_day_real",
		"merge_unit_real"]):
		assert(len(args) == 0)
		return {}
	match method:
		"build_selected_building_real":
			var building_name := Utils.str_to_enum(ENUMS.COMBATANT_NAME, args["building_name"])
			var location = str_to_var(args["location"])
			return {"building_name": building_name, "location": location}
		"move_to_real":
			return {"new_tile_pos": str_to_var(args["new_tile_pos"])}
		"use_hero_power_real":
			return {"power": Utils.enum_to_str(ENUMS.POWER, args[""])}
		"show_attack_panel":
			return {"tile_pos": str_to_var(args["tile_pos"])}
		"attack_real":
			return {"tile_pos": str_to_var(args["tile_pos"]), "analytic_only": str_to_var(args["analytic_only"])}
		"perform_resource_trade_real":
			return args
		"train_selected_unit_real":
			var unit_name = Utils.str_to_enum(ENUMS.COMBATANT_NAME, args["unit_name"])
			return {"unit_name": unit_name, "loc": str_to_var(args["loc"])}
		"synced_perform_research":
			var tech = Utils.str_to_enum(ENUMS.TECH, args["tech"])
			var player_name = Utils.str_to_enum(ENUMS.PLAYER_NAME, args["player_name"])
			return {"tech": tech, "player_name": player_name, "is_from_ruins": str_to_var(args["is_from_ruins"])}
	printerr("Unsupported method ", method)
	assert(false)
	return {}
