extends Node
class_name ComputePool

# Each requestor should have a unique name.
var funcs := {}

# Called every frame. 'delta' is the elapsed time since the previous frame.
func _process(_delta):
	for k in funcs.keys():
		var v = funcs[k]
		if not v:
			funcs.erase(k)
			continue
		var f: Callable = v.pop_back()
		f.call()
