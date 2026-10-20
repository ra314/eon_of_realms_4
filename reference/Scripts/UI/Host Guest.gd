extends Control

@onready var _root: Main = get_tree().get_root().get_node("Main")

# Called when the node enters the scene tree for the first time.
func _ready(): 
	# Back button
	$Back.button_up.connect(_root.scene_manager.load_previous_scene)
	$VBox/Label.text = ConstData.GAME_NAME
	
	$VBox/Host.button_down.connect(Callable(self,"_load_scene").bind("UI/Level Select"))
	$VBox/Guest.button_down.connect(Callable(self,"_load_scene").bind("UI/IP Select"))
