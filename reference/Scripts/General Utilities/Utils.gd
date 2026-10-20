class_name Utils

static func arg_min(arr: Array):
	return arr.find(arr.min())

static func arg_max(arr: Array):
	return arr.find(arr.max())

static func safe_erase(dict: Dictionary, value) -> void:
	var found = dict.erase(value)
	if not found:
		printerr("Could not find ", value, " in ", dict)

# Appplies a tranformation on the keys and values of a dictionary.
static func dict_map(dict: Dictionary, function: Callable) -> Dictionary:
	var result = {}
	for item in dict_items(dict):
		var lambda_val = function.call(item)
		result[lambda_val[0]] = lambda_val[1]
	return result

# Takes a function which operates on a key, value pair and returns bool to filter a dict.
static func dict_filter(dict: Dictionary, function: Callable) -> Dictionary:
	var result = {}
	for item in dict_items(dict):
		if function.call(item):
			result[item[0]] = item[1]
	return result

# Returns the key, value pairs of a dictionary as a 2d arr.
static func dict_items(dict: Dictionary) -> Array:
	var retval = []
	for key in dict:
		retval.append([key, dict[key]])
	return retval

static func dict_comprehension(arr: Array, function: Callable) -> Dictionary:
	var result = {}
	for item in arr:
		var key_val = function.call(item)
		result[key_val[0]] = key_val[1]
	return result

static func dict_zip(keys: Array, values: Array) -> Dictionary:
	var retval := {}
	assert(len(keys) == len(values))
	for i in range(len(keys)):
		if keys[i] in retval:
			assert(false)
		retval[keys[i]] = values[i]
	return retval

static func array_zip(arr1: Array, arr2: Array) -> Array:
	assert(len(arr1) == len(arr2))
	return range(len(arr1)).map(func(i): return [arr1[i], arr2[i]])

static func sum(arr: Array):
	if len(arr) == 0:
		return 0
	return arr.reduce(plus)

static func plus(accum, number):
	return accum + number

static func manhattan_distance(vec1: Vector2i, vec2: Vector2i) -> float:
	return abs(vec1.x-vec2.x) + abs(vec1.y-vec2.y)

static func flatten(arr: Array) -> Array:
	var new_array = []
	for item in arr:
		if item is Array:
			new_array.append_array(item)
		else:
			new_array.append(item)
	return new_array

static func array_custom_min_2(arr: Array, key: Callable) -> Variant:
	assert(len(arr)!=0)
	var min_val = arr[0]
	var min_key = key.call(min_val)
	for a in arr:
		var new_key = key.call(a)
		if new_key < min_key:
			min_val = a
			min_key = new_key
	return min_val

static func array_custom_max_2(arr: Array, key: Callable) -> Variant:
	assert(len(arr)!=0)
	var max_val = arr[0]
	var max_key = key.call(max_val)
	for a in arr:
		var new_key = key.call(a)
		if new_key > max_key:
			max_val = a
			max_key = new_key
	return max_val

static func array_custom_min(arr: Array, smaller: Callable) -> Variant:
	assert(len(arr)!=0)
	return arr.reduce(func(min_value, val): return val if smaller.call(val, min_value) else min_value)

static func array_custom_max(arr: Array, bigger: Callable) -> Variant:
	assert(len(arr)!=0)
	return arr.reduce(func(max_value, val): return val if bigger.call(val, max_value) else max_value)

static func select_remaining(array, item):
	array = array.duplicate()
	array.erase(item)
	assert(len(array)==1)
	return array[0]

static func to_upper_snake_case(string) -> String:
	return "_".join(string.capitalize().split(" "))

static func enum_to_str(enum_database: Dictionary, index: int) -> String:
	return enum_database.keys()[index]

static func str_to_enum(enum_database: Dictionary, name: String) -> int:
	return enum_database.get(name.to_upper())

static func tween(x: int, y: int) -> Array:
	var increment: int = sign(y-x)
	return range(x,y+increment,increment)

static func free_and_remove_children(node: Node):
	for child in node.get_children():
		node.remove_child(child)
		child.queue_free()

static func erase(x: Array, value) -> Array:
	x.erase(value)
	return x

static func get_dropdown_selection(x: OptionButton) -> String:
	return x.get_item_text(x.get_selected_id())

# Returns -1 if item is not found.
static func find_dropdown_text_idx(x: OptionButton, string: String) -> int:
	var idx := -1
	for i in range(x.item_count):
		if x.get_item_text(i) == string:
			return i
	return idx

static func set_dropdown_text(x: OptionButton, string: String) -> void:
	var idx := find_dropdown_text_idx(x, string)
	if idx != -1:
		x.select(idx)
		return
	printerr("Could not find item %s in option button" % string)
	assert(false)

static func remove_dropdown_text(x: OptionButton, string: String) -> void:
	var idx := find_dropdown_text_idx(x, string)
	if idx != -1:
		x.remove_item(idx)
		return
	printerr("Could not find item %s in option button" % string)
	assert(false)

static func posmod(x: Vector2i, y: Vector2i) -> Vector2i:
	return Vector2i(posmod(x.x, y.x), posmod(x.y, y.y))

static func vec_max(v: Vector2i) -> int:
	return max(v.x, v.y)

static func vec_min(v: Vector2i) -> int:
	return min(v.x, v.y)

# https://www.geeksforgeeks.org/python-program-to-convert-integer-to-roman/
# Function to calculate Roman values
static func to_roman(num: int):
	# Storing roman values of digits from 0-9
	# when placed at different places
	var m : Array[String] = ["", "M", "MM", "MMM"]
	var c : Array[String] = ["", "C", "CC", "CCC", "CD", "D",
		"DC", "DCC", "DCCC", "CM "]
	var x : Array[String] = ["", "X", "XX", "XXX", "XL", "L",
		"LX", "LXX", "LXXX", "XC"]
	var i : Array[String] = ["", "I", "II", "III", "IV", "V",
		"VI", "VII", "VIII", "IX"]
	
	# Converting to roman
	@warning_ignore("integer_division")
	var thousands : String = m[floori(num / 1000)]
	@warning_ignore("integer_division")
	var hundreds : String = c[floori((num % 1000) / 100)]
	@warning_ignore("integer_division")
	var tens : String = x[floori((num % 100) / 10)]
	var ones : String = i[num % 10]
	
	var ans : String = (thousands + hundreds + tens + ones)
	
	return ans

# https://www.delftstack.com/howto/python/roman-to-integer-python/
static func from_roman(roman: String):
	# dictionary to store the roman-integer values
	var map_symbols : Dictionary = {"I": 1, "V": 5, "X": 10, "L": 50, "C": 100, "D": 500, "M": 1000}
	
	var ans : int = 0
	for i in range(len(roman)):
		if i > 0 and map_symbols[roman[i]] > map_symbols[roman[i - 1]]:
			ans += map_symbols[roman[i]] - 2 * map_symbols[roman[i - 1]]
		else:
			ans += map_symbols[roman[i]]
	return ans

static func disconnect_signal(object: Object, sig: Signal) -> void:
	for entry in object.get_signal_connection_list(sig.get_name()):
		var sig_ref := entry["signal"] as Signal
		var call_ref := entry["callable"] as Callable
		if object.is_connected(sig_ref.get_name(), call_ref):
			sig_ref.disconnect(call_ref)

static func disconnect_signals(object: Object, signals: Array[Signal]) -> void:
	for sig in signals:
		disconnect_signal(object, sig)

static func disconnect_all(object: Object):
	for sig in object.get_signal_list():
		for entry in object.get_signal_connection_list(sig["name"]):
			disconnect_signal(object, entry["signal"] as Signal)

static func format_seconds(time : float, use_milliseconds : bool) -> String:
	var minutes := time / 60
	var seconds := fmod(time, 60)

	if not use_milliseconds:
		return "%02d:%02d" % [minutes, seconds]

	var milliseconds := fmod(time, 1) * 100

	return "%02d:%02d:%02d" % [minutes, seconds, milliseconds]

static func get_existing_path_cost(astar: AStar2D, path: Array) -> float:
	return Utils.sum(Array(path).map(func(x): return astar.get_point_weight_scale(hash(x as Vector2i))))

static func get_path_cost(astar: AStar2D, start_id: int, end_id: int) -> float:
	var path: Array[Vector2i]
	path.assign(astar.get_point_path(start_id, end_id))
	return get_existing_path_cost(astar, path)

# https://stackoverflow.com/questions/20156/is-there-an-easy-way-to-create-ordinals-in-c
static func get_ordinal(num: int) -> String:
	if num <= 0: 
		return str(num)
	match num % 100:
		11:
			return str(num) + "th";
		12:
			return str(num) + "th";
		13:
			return str(num) + "th";
	
	match num % 10:
		1:
			return str(num) + "st";
		2:
			return str(num) + "nd";
		3:
			return str(num) + "rd";
		_:
			return str(num) + "th";
