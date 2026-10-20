class_name MapReader

static func validate_and_convert_to_vec(vec_string: String) -> Vector2i:
	var vector_match_regex: RegEx = RegEx.new()
	var err = vector_match_regex.compile("\\(\\d+, \\d+\\)")
	if err: printerr("Failed to compile regex: " + str(err))
	assert(len(vector_match_regex.search(vec_string).strings)==1)
	return str_to_var("Vector2i" + vec_string)

static func _validate_map_and_convert(map: Dictionary) -> Dictionary:
	# Check that all required keys are present
	for map_key in ConstData.MAP_KEYS:
		assert(map_key in map)
	
	assert(map["description"] is String)
	
	map["map_size"] = validate_and_convert_to_vec(map["map_size"])
	
	assert(map["spawn_positions"] is Array)
	for pos_2_unit_type in map["spawn_positions"]:
		assert(pos_2_unit_type is Dictionary)
		for str_pos in pos_2_unit_type.keys():
			var c_name = Utils.str_to_enum(ENUMS.COMBATANT_NAME,pos_2_unit_type[str_pos])
			var vec_pos = validate_and_convert_to_vec(str_pos)
			pos_2_unit_type[vec_pos] = c_name
			pos_2_unit_type.erase(str_pos)
			assert(vec_pos < map["map_size"])
	
	assert(map["game_map"] is Array)
	assert(len(map["game_map"]) == map["map_size"].y)
	for tile_type_arr in map["game_map"]:
		assert(tile_type_arr is Array)
		assert(len(tile_type_arr) == map["map_size"].x)
		for i in range(len(tile_type_arr)):
			tile_type_arr[i] = Utils.str_to_enum(ENUMS.TILE_TYPE,tile_type_arr[i])
	
	assert(map["resources"] is Dictionary)
	for str_pos in map["resources"].keys():
		var r_name = Utils.str_to_enum(ENUMS.RESOURCE,map["resources"][str_pos])
		var vec_pos = validate_and_convert_to_vec(str_pos)
		map["resources"][vec_pos] = r_name
		map["resources"].erase(str_pos)
		assert(vec_pos < map["map_size"])
	
	return map

static func read_map(map_name: String) -> Dictionary:
	var file = FileAccess.open("res://Maps/" + map_name.to_snake_case() + ".txt", FileAccess.READ)
	var map = JSON.parse_string(file.get_as_text())
	if map == null:
		printerr("Failed to parse map as JSON")
		assert(false)
	return _validate_map_and_convert(map)

static func _validate_map_and_write(map: Dictionary) -> Dictionary:
	# Check that all required keys are present
	for map_key in ConstData.MAP_KEYS:
		assert(map_key in map)
	
	assert(map["description"] is String)
	assert(map["map_size"] is Vector2i)
	assert(map["spawn_positions"] is Array)
	for pos_2_unit_type in map["spawn_positions"]:
		assert(pos_2_unit_type is Dictionary)
		for vec_pos in pos_2_unit_type.keys():
			assert(vec_pos < map["map_size"])
			var unit_type_str = Utils.enum_to_str(ENUMS.COMBATANT_NAME, pos_2_unit_type[vec_pos])
			pos_2_unit_type[vec_pos] = unit_type_str
	
	assert(map["game_map"] is Array)
	assert(len(map["game_map"]) == map["map_size"].y)
	for tile_type_arr in map["game_map"]:
		assert(tile_type_arr is Array)
		assert(len(tile_type_arr) == map["map_size"].x)
		for i in range(len(tile_type_arr)):
			tile_type_arr[i] = Utils.enum_to_str(ENUMS.TILE_TYPE,tile_type_arr[i])
	
	assert(map["resources"] is Dictionary)
	for vec_pos in map["resources"].keys():
		assert(vec_pos < map["map_size"])
		map["resources"][vec_pos] = Utils.enum_to_str(ENUMS.RESOURCE,map["resources"][vec_pos])
	
	return map

static func write_map(map_name: String, map: Dictionary) -> void:
	var file := FileAccess.open("res://Maps/" + map_name.to_snake_case() + ".txt", FileAccess.WRITE)
	var json_map := _validate_map_and_write(map)
	file.store_string(JSON.stringify(json_map, "\t"))
