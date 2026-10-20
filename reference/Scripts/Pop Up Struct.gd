class_name PopUpStruct

var p_name: int
var node: Node
var tear_down: Callable
var build_up: Callable

static func init(_p_name: int, _node: Node, _tear_down: Callable, _build_up: Callable) -> PopUpStruct:
	return PopUpStruct.new().initt(_p_name, _node, _tear_down, _build_up)

func initt(_p_name: int, _node: Node, _tear_down: Callable, _build_up: Callable) -> PopUpStruct:
	p_name = _p_name
	node = _node
	tear_down = _tear_down
	build_up = _build_up
	return self
