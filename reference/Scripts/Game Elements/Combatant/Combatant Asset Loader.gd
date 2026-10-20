extends Node
class_name CombatantAssetLoader

static func _get_asset_folder(is_building: bool, is_animated:bool) -> String:
	if is_building: 
		return "res://Assets/Buildings/"
	if is_animated:
		return "res://Assets/Units/Animations/"
	return "res://Assets/Units/Sprites/"

static func _get_building_progress_sprite(combatant: ENUMS.COMBATANT_NAME) -> Resource:
	match combatant:
		ENUMS.COMBATANT_NAME.CASTLE:
			return load("res://Assets/Buildings/Progress_Castle.png")
		ENUMS.COMBATANT_NAME.FARM:
			return load("res://Assets/Buildings/Progress_Farm.png")
		_:
			return load("res://Assets/Buildings/Progress_Building.png")

static func _get_civ_name_accounting_for_similar_styles(civ_enum: ENUMS.CIV) -> String:
	# Franks and Britons have the same asset style
	if civ_enum == ENUMS.CIV.FRANK: civ_enum = ENUMS.CIV.BRITON
	# Mongols and Saracen have the same asset style
	if civ_enum == ENUMS.CIV.MONGOL: civ_enum = ENUMS.CIV.SARACEN
	return Utils.enum_to_str(ENUMS.CIV,civ_enum).capitalize()

static func get_asset(civ_enum: ENUMS.CIV, combatant: ENUMS.COMBATANT_NAME, 
	is_building: bool, is_being_built: bool, is_animated: bool) -> Resource:
	if is_being_built: return _get_building_progress_sprite(combatant)
	var texture_name = Utils.to_upper_snake_case(Utils.enum_to_str(ENUMS.COMBATANT_NAME, combatant))
	var civ_name = _get_civ_name_accounting_for_similar_styles(civ_enum)
	var file_path = _get_asset_folder(is_building, is_animated)
	var extension = ".tres" if is_animated else ".png"
	file_path += texture_name
	# Check if a civ specific design exists.
	if FileAccess.file_exists(file_path+"_" + civ_name + extension):
		return load(file_path+"_" + civ_name + extension)
	if FileAccess.file_exists(file_path + extension):
		return load(file_path + extension)
	return null
