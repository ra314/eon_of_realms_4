extends Node2D
class_name Market

var b: Building
var _trainables: Array[ENUMS.COMBATANT_NAME]

func init(_b: Building) -> Market:
	b = _b
	name = _b.name + "-MARKET"
	b.P.player.day_starting.connect(refresh_trainables)
	b.P.player.aging_up.connect(refresh_trainables)
	return self

func refresh_trainables() -> void:
	var possible_units = {}
	for building in ConstData.BUILDING_NAME_TO_AGE_TO_UNITS.keys():
		if building == ENUMS.COMBATANT_NAME.TOWN_CENTER: continue
		if building == ENUMS.COMBATANT_NAME.CASTLE: continue
		if building == ENUMS.COMBATANT_NAME.MARKET: continue
		# Makes no sense for naval units to be built on land.
		# Although I suppose you could build a market adjacent to water, 
		# but I'm not going to deal with that.
		if building == ENUMS.COMBATANT_NAME.PORT: continue
		# Markets are supposed to be for mercenaries, not men of faith.
		if building == ENUMS.COMBATANT_NAME.CHURCH: continue
		HashSet.add_all(possible_units, ConstData.BUILDING_NAME_TO_AGE_TO_UNITS[building].get(b.P.player.age, []))
	possible_units = possible_units.keys()
	
	_trainables.clear()
	b.P.gm.logger.log_info("Using RNG to pick units for the market.")
	_trainables.assign(RANDOM.sample(possible_units, 3))

func get_trainables() -> Array[ENUMS.COMBATANT_NAME]:
	return _trainables
