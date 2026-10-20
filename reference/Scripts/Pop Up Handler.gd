class_name PopUpHandler

var curr_pop_up: PopUpStruct # NULLABLE
var name_to_pop_up := {}
var logger: Logger

func init_name_to_pop_up(pop_up_structs: Array[PopUpStruct]):
	for struct in pop_up_structs:
		if struct.p_name in name_to_pop_up:
			var err_msg := "Name: (%s) was already in map (%v)" % [struct.p_name, name_to_pop_up]
			logger.log_error("PopUpHandler.get_node", err_msg)
			continue
		name_to_pop_up[struct.p_name] = struct

func init(pop_up_structs: Array[PopUpStruct], _logger: Logger) -> PopUpHandler:
	init_name_to_pop_up(pop_up_structs)
	logger = _logger
	return self

func get_node(p_name) -> PopUpStruct:
	if not p_name in name_to_pop_up:
		var err_msg := "Could not find name (%s) in map (%v)" % [p_name, name_to_pop_up]
		logger.log_error("PopUpHandler.get_node", err_msg)
		return PopUpStruct.init(0, Node2D.new(), func(): pass, func(): pass)
	return name_to_pop_up[p_name]

func tear_down(args):
	curr_pop_up.tear_down.callv(args)
	curr_pop_up.node.visible = false
	curr_pop_up = null

func build_up(args, p_name):
	curr_pop_up = name_to_pop_up[p_name]
	curr_pop_up.node.visible = true
	curr_pop_up.build_up.callv(args)

func pressed(p_name, args):
	if curr_pop_up == null:
		build_up(args, p_name)
	elif curr_pop_up.p_name == p_name:
		tear_down(args)
	else:
		tear_down(args)
		build_up(args, p_name)
