extends Control

func clear_techs():
	for child in %Techs_Dark.get_children().duplicate():
		if child == null:
			continue
		
		child.queue_free()
	for child in %Techs_Feudal.get_children().duplicate():
		if child == null:
			continue
		
		child.queue_free()
	for child in %Techs_Castle.get_children().duplicate():
		if child == null:
			continue
		
		child.queue_free()
	for child in %Techs_Imperial.get_children().duplicate():
		if child == null:
			continue
		
		child.queue_free()

func show_description(tech: ENUMS.TECH, researcher: Player):
	var tech_data : TechData = ConstData.TECH_NAME_TO_DATA[tech]
	var building_required = tech_data.building_required
	var costs : Vector2i = tech_data.get_food_and_gold_cost(researcher)
	var description = tech_data.desc_short
	var tech_name : String = Utils.enum_to_str(ENUMS.TECH, tech).capitalize()
	
	%Food_Cost.text = str(costs.x)
	%Gold_Cost.text = str(costs.y)
	%Tech_Name.text = tech_name
	%Tech_Desc.text = description
	
	var texture : Texture2D = CombatantAssetLoader.get_asset(researcher.civ_enum, building_required, true, false, false)
	var ages : AgeViewer = %Age_Viewer
	ages.set_age(tech_data.age)
	%Building_Texture.texture = texture
	
func populate_techs(researcher: Player):
	clear_techs()
	
	for tech : ENUMS.TECH in ConstData.TECH_NAME_TO_DATA.keys():
		var tech_data : TechData = ConstData.TECH_NAME_TO_DATA[tech]
		var age_name = tech_data.age
		var vbox = get_node("%Techs_" + Utils.enum_to_str(ENUMS.AGE, age_name).capitalize())
		var checkbox = CheckBox.new()
		var tech_name : String = Utils.enum_to_str(ENUMS.TECH, tech).capitalize()
		checkbox.text = tech_name
		checkbox.add_theme_font_size_override("font_size", 30)
		# Disable techs that you can't research
		if TechTree.can_research(tech, researcher) != "":
			checkbox.disabled = true
		# Disable techs that you have researched and mark them as done
		if tech in researcher.techs:
			checkbox.set_pressed(true)
			checkbox.disabled = true
		checkbox.mouse_entered.connect(func(): show_description(tech, researcher))
		checkbox.button_up.connect(func(): researcher.gm.perform_research(tech))
		vbox.add_child(checkbox)
