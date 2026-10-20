class_name UnitData

var speed: int
var attack_range: int
var abilities: Dictionary # Hashset of ENUMS.ABILITY
var combatant_type: ENUMS.COMBATANT_TYPE
var attack_stat: int
var defense_stat: int
var food_cost: int
var gold_cost: int
var sight: int

func init(_speed: int, _attack_range: int, _abilities: Array, 
			_combatant_type: ENUMS.COMBATANT_TYPE, 
			_attack_stat: int, _defense_stat: int,
			_food_cost: int, _gold_cost: int, _sight: int) -> UnitData:
	speed = _speed
	attack_range = _attack_range
	abilities = HashSet.neww(_abilities)
	combatant_type = _combatant_type
	attack_stat = _attack_stat
	defense_stat = _defense_stat
	food_cost = _food_cost
	gold_cost = _gold_cost
	sight = _sight
	return self

func get_food_and_gold_cost(trained_in_market: bool, unit_name: ENUMS.COMBATANT_NAME, player: Player) -> Vector2i:
	var new_cost := Vector2i(food_cost, gold_cost)
	# If you're being spawned on a market, that means you were trained by the market
	# So we apply the market surcharge
	if trained_in_market:
		if UnitData.is_mercenary(unit_name):
			new_cost += Vector2i(0, ConstData.MARKET_GOLD_UPCHARGE_RATE)
		# Cost of all mercenaries is reduced by -25g.
		if ENUMS.TECH.MERCHANTS in player.techs:
			new_cost -= Vector2i(0, 25)
	# Cost of INF units is reduced by -15g/15f.
	if ENUMS.TECH.CONSCRIPTION in player.techs:
		if combatant_type == ENUMS.COMBATANT_TYPE.INFANTRY:
			new_cost -= Vector2i(15, 15)
	# Cost of CAV units is reduced by -15g/15f
	if ENUMS.TECH.HUSBANDRY in player.techs:
		if combatant_type == ENUMS.COMBATANT_TYPE.CAVALRY:
			new_cost -= Vector2i(15, 15)
	# Cost of NAV units is reduced by -15g/15f
	if ENUMS.TECH.GOOD_HUNTING in player.techs:
		if combatant_type == ENUMS.COMBATANT_TYPE.NAVAL:
			new_cost -= Vector2i(15, 15)
	# Cost of all RGD units is reduced by -15g/15f.
	if ENUMS.TECH.TOURNAMENTS in player.techs:
		if combatant_type == ENUMS.COMBATANT_TYPE.RANGED:
			new_cost -= Vector2i(15, 15)
	# Cost of siege units is reduced by -15g/15f.
	if ENUMS.TECH.MECH_GUILD in player.techs:
		if combatant_type == ENUMS.COMBATANT_TYPE.SIEGE:
			new_cost -= Vector2i(15, 15)
	# Today, all units cost -20g/-20f less.
	if ENUMS.POWER.WARRIOR_CODE in player.active_powers or \
		ENUMS.POWER.RECRUIT_FOR_THE_CAUSE in player.active_powers:
		new_cost -= Vector2i(20, 20)
	return new_cost

static func is_mercenary(name: ENUMS.COMBATANT_NAME) -> bool:
	return name in MERCENARY_ENUMS
static func is_horse(name: ENUMS.COMBATANT_NAME) -> bool:
	return name in HORSE_COMBATANT_ENUMS
static func is_ranged_siege_unit(name: ENUMS.COMBATANT_NAME) -> bool:
	return name in RANGED_SIEGE_UNIT_ENUMS

static var MERCENARY_ENUMS = {
	ENUMS.COMBATANT_NAME.VIKING_BERSERKERS:1, 
	ENUMS.COMBATANT_NAME.CHINESE_CHU_KO_NU:1, 
	ENUMS.COMBATANT_NAME.PERSIAN_WAR_ELEPHANTS:1, 
	ENUMS.COMBATANT_NAME.TURKISH_JANISSARIES:1,
	ENUMS.COMBATANT_NAME.CELTIC_WOAD_RAIDERS:1, 
	ENUMS.COMBATANT_NAME.KNIGHTS_TEMPLAR:1,

	ENUMS.COMBATANT_NAME.ELITE_VIKING_BERSERKERS:1, 
	ENUMS.COMBATANT_NAME.ELITE_CHINESE_CHU_KO_NU:1, 
	ENUMS.COMBATANT_NAME.ELITE_PERSIAN_WAR_ELEPHANTS:1, 
	ENUMS.COMBATANT_NAME.ELITE_TURKISH_JANISSARIES:1,
	ENUMS.COMBATANT_NAME.ELITE_CELTIC_WOAD_RAIDERS:1,
	ENUMS.COMBATANT_NAME.ELITE_KNIGHTS_TEMPLAR:1}
static var RANGED_SIEGE_UNIT_ENUMS = {
	ENUMS.COMBATANT_NAME.SCORPIONS:1, 
	ENUMS.COMBATANT_NAME.ONAGERS:1,
	ENUMS.COMBATANT_NAME.TREBUCHET:1, 
	ENUMS.COMBATANT_NAME.BOMBARD_CANNONS:1,
	ENUMS.COMBATANT_NAME.HEAVY_SCORPIONS:1,}
static var HORSE_COMBATANT_ENUMS = {
	ENUMS.COMBATANT_NAME.SCOUT_CAVALRY:1,
	ENUMS.COMBATANT_NAME.LIGHT_CAVALRY:1,ENUMS.COMBATANT_NAME.KNIGHTS:1,
	ENUMS.COMBATANT_NAME.KNIGHTS_TEMPLAR:1, ENUMS.COMBATANT_NAME.CAVALIERS:1,
	ENUMS.COMBATANT_NAME.PALADINS:1, ENUMS.COMBATANT_NAME.ELITE_KNIGHTS_TEMPLAR:1,
	ENUMS.COMBATANT_NAME.RICHARD_THE_LIONHEART:1}
