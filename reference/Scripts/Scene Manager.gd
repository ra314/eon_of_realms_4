extends Node2D

class_name SceneManager

var _root: Main
var loaded_scene_history = []

func _init(root: Main):
	_root = root

func _load_scene(scene_name: String):
	var scene: String = 'res://Scenes/' + scene_name + '.tscn' 
	if name != "UI/Help Menu":
		loaded_scene_history.append(scene_name)
	return load(scene).instantiate()

func _get_curr_scene():
	return _root.get_children()[0]

func _replace_scene(scene):
	var container = _get_curr_scene()
	Utils.free_and_remove_children(container)
	container.replace_by(scene)

var saved_scene = null

func save_and_hide_current_scene():
	_root.get_children()[0].visible = false
	# CL = Canvas Layer
	# C = Control Node
	_root.get_children()[0].get_node("CL/C").visible = false

func load_saved_scene():
	_root.remove_child(_root.get_children()[1])
	_root.get_children()[0].visible = true
	_root.get_children()[0].get_node("CL/C").visible = true

func reset():
	loaded_scene_history = []
	saved_scene = null

func load_previous_scene():
	var what_was_the_name_of_the_current_scene = _get_curr_scene().name
	# Removing the current scene from history
	loaded_scene_history.pop_back()
	# Removing the previous scene from history since we're going to load it again
	var prev_scene_str = loaded_scene_history.pop_back()
	# Loading the previous scene
	var scene = _load_scene(prev_scene_str)
	_replace_scene(scene)
	scene.revert_side_effects(what_was_the_name_of_the_current_scene)
