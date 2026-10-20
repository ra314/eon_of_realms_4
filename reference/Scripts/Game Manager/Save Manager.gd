class_name SaveManager

static func get_save_file_name(day: int, dir: DirAccess, p_name: ENUMS.PLAYER_NAME) -> String:
	return "%s/D%02dP%d" % [dir.get_current_dir(), day, p_name]

static func pick_new_save_dir(map_name: String) -> DirAccess:
	var dir_name := Time.get_datetime_string_from_system() + " " + map_name
	# Windows doesn't play with ":"
	dir_name = dir_name.replace(":", "-")
	var save_dir := DirAccess.open("res://Saves/")
	return pick_dir_with_no_conflict(save_dir, dir_name)

static func pick_dir_with_no_conflict(dir: DirAccess, dir_name: String) -> DirAccess:
	var existing_dir_names := HashSet.neww(dir.get_directories())
	var i = 0
	var new_dir_name = dir_name
	while new_dir_name in existing_dir_names:
		i += 1
		new_dir_name = dir_name + ("(%d)" % [i])
	# Create the new non existent folder
	var err = dir.make_dir(new_dir_name)
	assert(!err)
	return DirAccess.open("res://Saves/"+new_dir_name)

static func save_game_state(replay_mode: bool, day: int, dir: DirAccess, p_name: ENUMS.PLAYER_NAME, contents: Dictionary) -> void:
	# We don't want to save when we're in replay mode.
	# This is to avoid overwriting the files we're reading from.
	if replay_mode:
		return
	var file_name := get_save_file_name(day, dir, p_name)
	var file = FileAccess.open(file_name+".dat", FileAccess.WRITE)
	file.store_string(JSON.stringify(contents, "\t"))

static func load_game_stats(dir: DirAccess) -> Array:
	var retval := {}
	# We rely on the fact that get_files() returns in alphabetical order to ensure
	# that we ready later day saves after earlier day saves.
	for file_name in dir.get_files():
		# Skip report logging file.
		if file_name.ends_with(".rpt"): continue
		var file := FileAccess.open(dir.get_current_dir()+"/"+file_name, FileAccess.READ)
		var json = JSON.parse_string(file.get_as_text())
		for player_json in json["players"]:
			if player_json["name"] == "UNSET": continue
			var day_count = int(player_json["day_count"])
			if not (day_count in retval):
				retval[day_count] = {}
			retval[day_count][player_json["name"]] = player_json["stats"]
	# Remove any day where both players haven't completed.
	var num_players = retval.values().map(func(x): return len(x)).max()
	for key in retval.keys():
		var value = retval[key]
		if len(value) != num_players:
			retval.erase(key)
	return retval.values()

static func save_game_logs(replay_mode: bool, day: int, dir: DirAccess, p_name: ENUMS.PLAYER_NAME, logger: Logger) -> void:
	# We don't want to save when we're in replay mode.
	# This is to avoid overwriting the files we're reading from.
	if replay_mode:
		return
	logger.dump(get_save_file_name(day, dir, p_name))
