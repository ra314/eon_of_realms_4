extends Node

const DATA_PATH := "user://user_data.dat"
const SECTION_MULTIPLAYER := "Multiplayer"
const KEY_IP := "IP"
const KEY_NICKNAME := "Nickname"
var user_data : ConfigFile = null
func _init():
	user_data = ConfigFile.new()
	user_data.load(DATA_PATH)
	
	if not user_data:
		user_data = ConfigFile.new()
		write_defaults()

func write_defaults() -> void:
	user_data.set_value(SECTION_MULTIPLAYER, KEY_IP, "")
	user_data.set_value(SECTION_MULTIPLAYER, KEY_NICKNAME, "")
	user_data.save(DATA_PATH)

func get_property(section: String, key: String, default = null) -> Variant:
	return user_data.get_value(section, key, default)

func set_property(section: String, key: String, value: Variant) -> void:
	user_data.set_value(section, key, value)
	user_data.save(DATA_PATH)
