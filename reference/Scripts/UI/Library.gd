class_name Library
extends Control

const MIN_COL_WIDTH = 128
const FONT_SIZE = 20
func create_label(text: String) -> Label:
	var label = Label.new()
	label.text = text
	label.custom_minimum_size = Vector2i(MIN_COL_WIDTH, 0)
	label.update_minimum_size()
	label.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	label.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	label.add_theme_font_size_override("font_size", FONT_SIZE)
	label.add_theme_color_override("font_color", Color.from_string("305566", Color.BLACK))
	return label

func create_cbox() -> CenterContainer:
	var cbox = CenterContainer.new()
	cbox.custom_minimum_size = Vector2i(128, 128)
	cbox.update_minimum_size()
	return cbox

func write_age_titles():
	# Add labels for the name of each age
	var ages: Array = ENUMS.AGE.values()
	for age in ages:
		var label := create_label(Utils.enum_to_str(ENUMS.AGE, age))
		if age == ENUMS.AGE.UNSET:
			label.self_modulate = Color.TRANSPARENT
		%Ages.add_child(label)

const UI_DIVIDER_PREFAB : PackedScene = preload("res://Scenes/Game UI/UI_Divider.tscn")
func draw_buildings_and_units(gm: GameManager, player: Player):
	var ages: Array = ENUMS.AGE.values()
	ages.remove_at(ages.find(ENUMS.AGE.UNSET))
	# For each building, create a row
	for building in ConstData.BUILDING_NAME_TO_AGE_TO_UNITS:
		if not ExperimentFlags.NAVAL_UNITS:
			if building == ENUMS.COMBATANT_NAME.PORT:
				continue
		var hbox := HBoxContainer.new()
		%Rows.add_child(hbox)
		
		# Adds the Visual Divider between each building
		%Rows.add_child(UI_DIVIDER_PREFAB.instantiate())
		hbox.add_theme_constant_override("separation", 50)
		var cbox = create_cbox()
		hbox.add_child(cbox)
		var control : Control = Control.new()
		cbox.add_child(control)
		cbox.use_top_left = true
		control.add_child(Building.create_building(building, -Vector2i.ONE, gm, 
			player, false, false, false, 100, false, true, false, ""))
		cbox.custom_minimum_size.y = 256
		if building == ENUMS.COMBATANT_NAME.CASTLE:
			cbox.get_children()[0].scale *= 0.5
		else:
			control.get_children()[0].position = Vector2(64, 64)
			control.get_children()[0].scale *= 0.5
		# For each age, add create a vbox containing all the units for that age
		for age in ages:
			var vbox = VBoxContainer.new()
			hbox.add_child(vbox)
			var units = ConstData.BUILDING_NAME_TO_AGE_TO_UNITS[building].get(age, [])
			if units == []:
				vbox.add_child(create_label("NULL"))
			for unit in units:
				cbox = create_cbox()
				vbox.add_child(cbox)
				cbox.add_child(Unit.create_unit(unit, Vector2i(-1,-1), gm, 
					player, false, false, false, 100, 0, false, true, [], ""))

func initialize(gm: GameManager, player: Player):
	write_age_titles()
	draw_buildings_and_units(gm, player)
