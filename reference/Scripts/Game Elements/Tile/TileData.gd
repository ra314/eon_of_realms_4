class_name TileDatta

var speed_cost: int
var sight_cost: int
# Eg: 1.2 for a 20
var defense_boost: float
var range_boost: int
var sight_boost: int
var terrain_id: int
var buildings_allowed: String
var specials: String

func init(_speed_cost: int, _sight_cost: int, _defense_boost: float,
			_range_boost: int, _sight_boost: int, _terrain_id: int,
			_buildings_allowed: String, _specials: String) -> TileDatta:
	speed_cost = _speed_cost
	sight_cost = _sight_cost
	defense_boost = _defense_boost
	range_boost = _range_boost
	sight_boost = _sight_boost
	terrain_id = _terrain_id
	buildings_allowed = _buildings_allowed
	specials = _specials
	return self
