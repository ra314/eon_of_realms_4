class_name AgeViewer
extends Control

func set_age(age: ENUMS.AGE) -> void:
	for node : Control in get_children():
		if not node.name.begins_with("Age_"):
			continue
		
		node.visible = false
	
	get_node("%Age_" + Utils.enum_to_str(ENUMS.AGE, age).capitalize()).visible = true
