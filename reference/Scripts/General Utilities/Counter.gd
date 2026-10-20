class_name Counter

static func increment(dict: Dictionary, item) -> void:
	dict[item] = dict.get(item, 0)+1

static func decrement(dict: Dictionary, item) -> void:
	if dict[item] == 0:
		printerr("Key going below 0 in dict: " + str(item))
		return
	dict[item] -= 1
	if dict[item] == 0:
		dict.erase(item)
