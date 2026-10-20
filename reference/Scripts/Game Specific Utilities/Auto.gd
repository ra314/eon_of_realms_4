extends Node

var vec_2_tile = {}
var vec_2_unit = {}
var vec_2_building = {}
var vec_2_resource = {}
var node_name_to_combatant = {}
var node_name_to_player = {}

# We use these counters to give the nodes that we spawn, unique, consecutive
# and most importantly deterministic and reproducible names.
# This is important when we want to call an RPC from inside these nodes.
var unit_counter := 0
var tile_counter := 0
var building_counter := 0
var combatant_counter := 0
var player_counter := 0
var resource_counter := 0

# We rely on the building being returned first.
# This function is used to decide which combatant on a tile to attack.
# If a unit and a building are on a tile, then the unit is attacked, but not the building.
func get_occupied_combatant(tile_pos: Vector2i) -> Array[Combatant]:
	var retval: Array[Combatant] = []
	if tile_pos in vec_2_building:
		retval.append(vec_2_building[tile_pos].P)
	if tile_pos in vec_2_unit:
		retval.append(vec_2_unit[tile_pos].P)
	return retval

func get_all_buildings() -> Array[Building]:
	# Deduplicate values
	# This is only needed for buildings that occupy multiple tiles.
	# EG: Castle and Wonder
	var retval: Array[Building] = []
	retval.append_array(HashSet.neww(vec_2_building.values()).keys())
	return retval

func get_all_units() -> Array[Unit]:
	var retval: Array[Unit] = []
	for unit in AUTO.vec_2_unit.values():
		unit = unit as Unit
		if ExperimentFlags.NAVAL_UNITS:
			if unit.P.combatant_enum == ENUMS.COMBATANT_NAME.TRANSPORT_BOAT:
				for node_name in unit.contained_combatant_node_names:
					retval.append(node_name_to_combatant[node_name].C)
		retval.append(unit)
	return retval

func get_all_combatants() -> Array[Combatant]:
	var all = []
	all.append_array(get_all_units())
	all.append_array(get_all_buildings())
	var retval: Array[Combatant] = []
	retval.assign(all.map(func(x): return x.P))
	return retval
