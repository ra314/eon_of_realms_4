class_name ReplayManager

static func continue_replay(rpt_file: FileAccess, day: int, dir: DirAccess, p_name: ENUMS.PLAYER_NAME, logger: Logger, gm: GameManager) -> FileAccess:
	var rpt_file_name = SaveManager.get_save_file_name(day, dir, p_name)+".rpt"
	if rpt_file == null or rpt_file_name != rpt_file.get_path():
		rpt_file = load_rpt_file(rpt_file_name, logger)
	var line: String = rpt_file.get_line()
	if line.begins_with("WARNING") or line.begins_with("INFO"): 
		return rpt_file
	var dict = JSON.parse_string(line)
	assert(dict != null)
	var node_name = dict.get("key", "")
	var method = dict["method"]
	var args_raw = Logger.parse_rpc_args(method, dict["args"]).values()
	# We're just skipping replaying this method as a matter of convinience.
	# It doesn't affect the game state in any meaningful way.
	if method == "show_info_in_corner_real": 
		return rpt_file
	match dict['type']:
		"Unit":
			AUTO.node_name_to_combatant[node_name].C.callv(method, args_raw)
		"Villager":
			AUTO.node_name_to_combatant[node_name].C.villager.callv(method, args_raw)
		"Monk":
			AUTO.node_name_to_combatant[node_name].C.monk.callv(method, args_raw)
		"Hero":
			AUTO.node_name_to_combatant[node_name].C.hero.callv(method, args_raw)
		
		"Building":
			AUTO.node_name_to_combatant[node_name].C.callv(method, args_raw)
		"Castle":
			AUTO.node_name_to_combatant[node_name].C.Castle.callv(method, args_raw)
		"Church":
			AUTO.node_name_to_combatant[node_name].C.Church.callv(method, args_raw)
		"Market":
			AUTO.node_name_to_combatant[node_name].C.market.callv(method, args_raw)
		"Mill":
			AUTO.node_name_to_combatant[node_name].C.Mill.callv(method, args_raw)
		"TownCenter":
			AUTO.node_name_to_combatant[node_name].C.TownCenter.callv(method, args_raw)
		
		"Combatant":
			AUTO.node_name_to_combatant[node_name].callv(method, args_raw)
		"GameManager":
			gm.callv(method, args_raw)
		"Player":
			AUTO.node_name_to_player[node_name].callv(method, args_raw)
		_:
			assert(false)
	return rpt_file

static func load_rpt_file(file_name: String, logger: Logger) -> FileAccess:
	var file = FileAccess.open(file_name, FileAccess.READ)
	if file == null:
		logger.log_error("load_rpt_file", "Unable to find file with name " + file_name)
		assert(false)
	return file
