class_name BuildingData

var defense_stat: int
var food_income: int
var gold_income: int
var defense_boost: float
var food_cost: int
var gold_cost: int
var sight: int
var purpose: String
var age_when_first_available: ENUMS.AGE

func init(_defense_stat: int, _food_income: int, _gold_income: int, _defense_boost: float, 
			_food_cost: int, _gold_cost: int, _sight: int, _purpose: String, _age_when_first_available: ENUMS.AGE) -> BuildingData:
	defense_stat = _defense_stat
	food_income = _food_income
	gold_income = _gold_income
	defense_boost = _defense_boost
	food_cost = _food_cost
	gold_cost = _gold_cost
	sight = _sight
	purpose = _purpose
	age_when_first_available = _age_when_first_available
	return self

func get_food_and_gold_cost(player: Player) -> Vector2i:
	var mod := 1.0
	# Cost of buildings is reduced by 10%.
	if ENUMS.TECH.WHEELBARROW in player.techs:
		mod -= 0.1
	# Cost of buildings is reduced by 10%.
	if ENUMS.TECH.HAND_CART in player.techs:
		mod -= 0.1
	# Cost of buildings is reduced by 10%.
	if ENUMS.TECH.TREAD_CRANE in player.techs:
		mod -= 0.1
	var new_cost := Vector2i(Vector2i(food_cost, gold_cost)*mod)
	return new_cost
