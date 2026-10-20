class_name StatMods

# Should only be mutated through methods in this class
var _all_mods := {}
# https://github.com/godotengine/godot/issues/24215#issuecomment-445380023
# "I think it hashes the k value upon insertion, but then keeps a reference to the key value purely for returning the keys list...
# so theoretically values should still be accessible."
# We can use arrays as dictionary keys, just don't store the reference outside the dictionary to avoid potential mutation.

# Example
# {ENUMS.STAT.ATTACK : {[ENUMS.POWER.HIT_AND_RUN, "Combatant42"]: 0.25},
#  ENUMS.STAT.SPEED  : {[ENUMS.POWER.HIT_AND_RUN, "Combatant42"]: 2},
#  ENUMS.STAT.DEFENSE: {[ENUMS.TECH.SCALE_MAIL, ""]: 0.25}
# Each key is a 2-tuple
# First item in the tuple is the power or tech enum.
# Second item is the number of the combatant int he case of a power, or an empty string int eh case of a tech.
# The value of the nested dictionary is the value of the stat modification.
#
# Note that in the case of a power, both the power name and the hero name is required to uniquely identify the stat mod.
# This is because it's concievable that the same unit receives the same hero power from two different players.
# This could also happen if we allow people to have multiple heros on a single player.

func add_power_mod(stat: ENUMS.STAT, power: ENUMS.POWER, player: Player, hero_combatant_name: String, value) -> void:
	if stat not in _all_mods:
		_all_mods[stat] = {}
	var mod_key := [power, hero_combatant_name]
	_all_mods[stat][mod_key] = value
	player.day_starting.connect(func(): remove(stat, mod_key), CONNECT_ONE_SHOT)

func add_tech_mod(stat: ENUMS.STAT, tech: ENUMS.TECH, player: Player, value) -> void:
	if stat not in _all_mods:
		_all_mods[stat] = {}
	var mod_key := [tech, ""]
	_all_mods[stat][mod_key] = value
	var data: TechData = ConstData.TECH_NAME_TO_DATA[tech]
	# If it does not last only for the current age, then it is permanent.
	if not data.lasts_only_for_curr_age:
		return
	player.aging_up.connect(func(): remove(stat, mod_key), CONNECT_ONE_SHOT)

func remove(stat: ENUMS.STAT, mod_key: Array) -> void:
	if stat not in _all_mods:
		assert(false)
	var found = _all_mods[stat].erase(mod_key)
	assert(found)

func get_mods(stat: ENUMS.STAT) -> Dictionary:
	return _all_mods.get(stat, {}).duplicate()

static func convert_mod_key_to_description(mod_key: Array) -> String:
	if mod_key[1] == "":
		return "Tech: " + Utils.enum_to_str(ENUMS.TECH, mod_key[0]).to_lower()
	return "Power: " + Utils.enum_to_str(ENUMS.POWER, mod_key[0]).to_lower()

func to_json() -> Dictionary:
	var json_all_mods := {}
	for stat_enum: ENUMS.STAT in _all_mods:
		var stat_name := Utils.enum_to_str(ENUMS.STAT, stat_enum)
		var mods_for_stat: Dictionary = _all_mods[stat_enum]
		var json_mods_for_stat := {}
		for tuple: Array in mods_for_stat:
			var numeric_value = mods_for_stat[tuple]
			# We have a tech if the combatant name is an empty string
			if tuple[1] == "":
				var tech_name = Utils.enum_to_str(ENUMS.TECH, tuple[0])
				json_mods_for_stat[[tech_name, tuple[1]]] = numeric_value
			else:
				var power_name = Utils.enum_to_str(ENUMS.POWER, tuple[0])
				json_mods_for_stat[[power_name, tuple[1]]] = numeric_value
		json_all_mods[stat_name] = json_mods_for_stat
	return json_all_mods

static func from_json(json: Dictionary, player: Player) -> StatMods:
	var retval := StatMods.new()
	for stat_name: String in json:
		var stat_enum := Utils.str_to_enum(ENUMS.STAT, stat_name)
		var mods_for_stat: Dictionary = json[stat_name]
		for tuple_str: String in mods_for_stat:
			var tuple: Array = JSON.parse_string(tuple_str)
			var numeric_value = mods_for_stat[tuple_str]
			# We have a tech if the combatant name is an empty string
			if tuple[1] == "":
				var tech_enum = Utils.str_to_enum(ENUMS.TECH, tuple[0])
				retval.add_tech_mod(stat_enum, tech_enum, player, numeric_value)
			else:
				var power_enum = Utils.str_to_enum(ENUMS.POWER, tuple[0])
				retval.add_power_mod(stat_enum, power_enum, player, tuple[1], numeric_value)
	return retval
