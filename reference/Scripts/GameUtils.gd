class_name GameUtils

static func format_cost(food_and_gold_cost: Vector2i) -> String:
	return "(%df %dg)" % [food_and_gold_cost.x, food_and_gold_cost.y]

static func format_bonus(base_value: int, bonus_value: int) -> String:
	if bonus_value == 0:
		return str(base_value)
	if bonus_value > 0:
		return "%d + %d" % [base_value, bonus_value]
	return "%d - %d" % [base_value, bonus_value*-1]
