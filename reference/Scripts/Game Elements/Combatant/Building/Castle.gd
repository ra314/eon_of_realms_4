extends Node2D
class_name Castle

var b: Building
var _built_locations: Array[Vector2i]

func init(_b: Building) -> Castle:
	b = _b
	name = _b.name + "-CASTLE"
	_built_locations = MapTools.generate_square_tile_poss_in_map(b.P.tile_pos, b.P.tile_pos+Vector2i.ONE)
	for loc in _built_locations:
		AUTO.vec_2_building[loc] = _b
	return self

func get_trainables() -> Array[ENUMS.COMBATANT_NAME]:
	var castle_units := [] as Array[ENUMS.COMBATANT_NAME]
	# Add in the basic sword dude
	castle_units.assign([ConstData.AGE_TO_STARTING_UNIT[b.P.player.age]])
	if b.P.gm.are_civ_specials_enabled:
		# Add the civ specific castle unit
		castle_units.append(AGE_TO_CIV_TO_UNIT[b.P.player.age][b.P.player.civ_enum])
	else:
		# Add all special castle units.
		castle_units.append_array(AGE_TO_CIV_TO_UNIT[b.P.player.ager].values())
	return castle_units

func get_units_on_castle() -> Array[Unit]:
	var units := [] as Array[Unit]
	units.assign(_built_locations.map(func(loc: Vector2i): return AUTO.vec_2_unit.get(loc, null)))
	units.assign(units.filter(func(x: Unit): return x != null))
	return units

func has_villager() -> bool:
	return get_units_on_castle().any(
		func(x: Unit): return x.P.combatant_enum == ENUMS.COMBATANT_NAME.VILLAGER)

func die() -> void:
	for loc in _built_locations:
		Utils.safe_erase(AUTO.vec_2_building, loc)

const AGE_TO_CIV_TO_UNIT = {
  ENUMS.AGE.CASTLE: {
	ENUMS.CIV.BRITON: ENUMS.COMBATANT_NAME.LONGBOWMEN,
	ENUMS.CIV.FRANK: ENUMS.COMBATANT_NAME.THROWING_AXEMEN,
	ENUMS.CIV.MONGOL: ENUMS.COMBATANT_NAME.MANGUDAI,
	ENUMS.CIV.SARACEN: ENUMS.COMBATANT_NAME.MAMELUKES,
	ENUMS.CIV.JAPANESE: ENUMS.COMBATANT_NAME.SAMURAI
  },
  ENUMS.AGE.IMPERIAL: {
	ENUMS.CIV.BRITON: ENUMS.COMBATANT_NAME.ELITE_LONGBOWMEN,
	ENUMS.CIV.FRANK: ENUMS.COMBATANT_NAME.ELITE_THROWING_AXEMEN,
	ENUMS.CIV.MONGOL: ENUMS.COMBATANT_NAME.ELITE_MANGUDAI,
	ENUMS.CIV.SARACEN: ENUMS.COMBATANT_NAME.ELITE_MAMELUKES,
	ENUMS.CIV.JAPANESE: ENUMS.COMBATANT_NAME.ELITE_SAMURAI
  }
}
