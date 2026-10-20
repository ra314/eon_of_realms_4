extends Control

func filter_units_by_type(player_buildings: Array, combatant_enum: ENUMS.COMBATANT_NAME) -> Array:
	return player_buildings.filter(func(x): return x.P.combatant_enum == combatant_enum)

func initialize(player: Player):
	%Fish_Income.visible = not ExperimentFlags.NAVAL_UNITS
	%Name.text = Utils.enum_to_str(ENUMS.PLAYER_NAME, player.player_name).capitalize()
	
	var player_units : Array[Unit] = player.get_all_units()
	var player_buildings : Array[Building] = player.get_all_buildings()
	var mills : Array = filter_units_by_type(player_buildings, ENUMS.COMBATANT_NAME.MILL)
	var farms : Array = filter_units_by_type(player_buildings, ENUMS.COMBATANT_NAME.FARM)
	var fishing_boats : Array = filter_units_by_type(player_units, ENUMS.COMBATANT_NAME.FISHING_BOAT)
	var tcs : Array = filter_units_by_type(player_buildings, ENUMS.COMBATANT_NAME.TOWN_CENTER)
	var mines : Array = filter_units_by_type(player_buildings, ENUMS.COMBATANT_NAME.MINE)
	var wonders : Array = filter_units_by_type(player_buildings, ENUMS.COMBATANT_NAME.WONDER)
	var castles : Array = filter_units_by_type(player_buildings, ENUMS.COMBATANT_NAME.CASTLE)
	var churches : Array = filter_units_by_type(player_buildings, ENUMS.COMBATANT_NAME.CHURCH)
	
	var villagers : Array = filter_units_by_type(player_units, ENUMS.COMBATANT_NAME.VILLAGER)
	
	# Setting all the food
	var farm_food_output = Utils.sum(farms.map(func(x): return x.P.food_income))
	var mill_food_output = Utils.sum(mills.map(func(x): return x.P.food_income))
	var tc_food_output = Utils.sum(tcs.map(func(x): return x.P.food_income))
	var fishing_food_output = Utils.sum(fishing_boats.map(func(x): return x.P.food_income))
	var wonder_food_output = Utils.sum(wonders.map(func(x): return x.P.food_income))
	%Mill_Income.text = "Mills: " + str(mill_food_output)
	%Farm_Income.text = "Farms: " + str(farm_food_output)
	%Fish_Income.text = "Fishing " + str(fishing_food_output)
	%Extra_Food_Income.text = "TC+Wonder: " + str(tc_food_output+wonder_food_output)
	%Total_Food.text \
		= "+" + str(farm_food_output+mill_food_output+tc_food_output+wonder_food_output+fishing_food_output)
	
	var mine_gold_output = Utils.sum(mines.map(func(x): return x.P.gold_income))
	var tc_gold_output = Utils.sum(tcs.map(func(x): return x.P.gold_income))
	var wonder_gold_output =  Utils.sum(wonders.map(func(x): return x.P.gold_income))
	var relic_gold_output = Utils.sum(churches.map(func(x): return x.P.gold_income))
	%Mines_Income.text = "Mines: " + str(mine_gold_output)
	%Relic_Income.text = "Relics: " + str(relic_gold_output)
	%Extra_Gold_Income.text = "TC+Wonder: " + str(tc_gold_output+wonder_gold_output)
	%Total_Gold.text \
		= "+" + str(mine_gold_output + tc_gold_output + wonder_gold_output)
	
	%Total_Army.text = "%s/%s" % [len(player_units), player.calc_unit_cap()]
	%Total_Villagers.text = "Villagers: %s" % [len(villagers)]
	%Total_Military.text = "Military: %s" % [len(player_units) - len(villagers)]
	%Total_TC.text = "%s/%s" % [len(tcs), ConstData.MAX_TCS]
	%Total_Castle.text = "%s/%s" % [len(castles), player.calc_castle_cap()]
	
	%Day.text = "Day: " + str(player.day_count)
	%Age.text = "Age: " + Utils.enum_to_str(ENUMS.AGE, player.age)
	%Civ.text = "Civ: " + Utils.enum_to_str(ENUMS.CIV, player.civ_enum)
