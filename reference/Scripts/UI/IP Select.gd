extends Control

@onready var _root: Main = get_tree().get_root().get_node("Main")

# Called when the node enters the scene tree for the first time.
func _ready():
	pass

func back():
	_root.scene_manager.load_previous_scene()
	# Reverting side effects
	_root.scene_manager._get_curr_scene().revert_side_effects()

func _load_scene():
	# Slicing out the IP address
	var server_IP = %IP_Address.get_text()
	await _root.guest(server_IP)
	
	var scene = _root.scene_manager._load_scene("UI/Level Select")
	_root.scene_manager._replace_scene(scene)
