class_name HashSet

static func neww(values: Array) -> Dictionary:
	var sett = {}
	for value in values:
		sett[value] = true
	return sett

static func add_all(sett: Dictionary, arr: Array) -> void:
	for item in arr:
		sett[item] = true

static func add(sett: Dictionary, value) -> void:
	sett[value] = true

static func remove(sett: Dictionary, value) -> void:
	if value in sett:
		var found = sett.erase(value)
		if not found: printerr("Did not find key in dict: " + str(value))

static func remove_all(sett: Dictionary, values: Array) -> void:
	for value in values:
		remove(sett, value)

# Assumes both setts are similarly sized
static func intersection(sett1: Dictionary, sett2: Dictionary) -> Array:
	var retval = []
	for item in sett1:
		if item in sett2:
			retval.append(item)
	return retval
