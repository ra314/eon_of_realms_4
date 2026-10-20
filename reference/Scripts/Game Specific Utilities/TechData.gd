class_name TechData

var age: ENUMS.AGE
var building_required: ENUMS.COMBATANT_NAME
var food_cost: int
var gold_cost: int
var desc_short: String
var desc_long: String
var lasts_only_for_curr_age: bool

func init(_age: ENUMS.AGE, _building_required: ENUMS.COMBATANT_NAME, _food_cost: int, _gold_cost: int, \
	_desc_short: String, _desc_long: String, \
	_lasts_only_for_curr_age: bool) -> TechData:
	age = _age
	building_required = _building_required
	food_cost = _food_cost
	gold_cost = _gold_cost
	desc_short = _desc_short
	desc_long = _desc_long
	lasts_only_for_curr_age = _lasts_only_for_curr_age
	return self

func get_food_and_gold_cost(player: Player) -> Vector2i:
	var new_cost := Vector2i(food_cost, gold_cost)
	
	# Today's research is discounted by -50g/-50f.
	if player and ENUMS.POWER.PATRON_OF_THE_ARTS in player.active_powers:
		new_cost -= Vector2i(50, 50)
	return new_cost
