extends Node2D
class_name Church

var b: Building

func init(_b: Building) -> Church:
	b = _b
	name = _b.name + "-CHURCH"
	return self

func can_accept_relic() -> bool:
	if !b.P.is_holding_relic:
		if !b.P.is_just_born:
			if !b.is_surrendered:
				return true
	return false

func is_ressurect_allowed() -> bool:
	return b.P.gm.are_heros_enabled

func _can_ressurect() -> bool:
	# Find existing hero units
	var hero_enum : ENUMS.COMBATANT_NAME =  Hero.get_hero_for_civ(b.P.player.civ_enum)
	var all_units : Array[Unit] = b.P.player.get_all_units()
	var heroes : Array[Unit] = all_units.filter(func(x: Unit): \
		return x.P.combatant_enum == hero_enum)
	if not heroes.is_empty():
		return false
	if b.P.player.is_at_unit_cap():
		return false
	if b.P.tile_pos in AUTO.vec_2_unit:
		return false
	# Check if the player has sufficient funds.
	var data : UnitData = ConstData.UNIT_NAME_TO_DATA[hero_enum]
	return b.P.player.food >= data.food_cost and b.P.player.gold >= data.gold_cost

func _get_ressurectables() -> Array[ENUMS.COMBATANT_NAME]:
	var heros: Array[ENUMS.COMBATANT_NAME] = []
	if b.P.gm.are_civ_specials_enabled:
		return [Hero.get_hero_for_civ(b.P.player.civ_enum)] as Array[ENUMS.COMBATANT_NAME]
	heros.append_array(Hero.HERO_ENUMS.keys())
	return heros

func _get_unit_info(hero: ENUMS.COMBATANT_NAME) -> String:
	var unit_name : String = Utils.enum_to_str(ENUMS.COMBATANT_NAME,hero).to_lower()
	var unit_data: UnitData = ConstData.UNIT_NAME_TO_DATA[hero]
	return unit_name + " " + GameUtils.format_cost(unit_data.get_food_and_gold_cost(false, hero, b.P.player))

func show_ressurect_menu() -> void:
	var unit_infos := _get_ressurectables().map(_get_unit_info)
	b.P.create_popup_menu(unit_infos, b.train_selected_unit, not _can_ressurect())
	b.P.menu.item_focused.connect(func(x): b.P.show_prospective_combatant_info(x, false))

# OG income produced is 100
# But since mines produce 150 on their own, I feel this is a pittance.
# And while 200 is a lot, this should be balanced by the techs 
# which increase mine income. Using the tech to increase relic income by 50%
# will put you effectively at 300. Which is 3 units worth.
const RELIC_GOLD_INCOME = 200
func get_income() -> int:
	if b.P.is_holding_relic:
		return RELIC_GOLD_INCOME
	return 0
