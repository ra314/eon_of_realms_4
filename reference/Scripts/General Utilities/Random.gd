extends Node

var rng := RandomNumberGenerator.new()

func _ready():
	rng.randomize()

@rpc("call_local")
func set_seed(_seed: int, _state: int) -> void:
	rng.seed = _seed
	rng.state = _state

func select_random(array):
	return array[index_random(array)]

func index_random(array):
	return rng.randi_range(0, len(array)-1)

# Works by creating an array the same size as the input that contains indices.
func sample(array: Array, n: int) -> Array:
	assert(n <= len(array), "n cannot be greater than the length of the array")

	var indices := range(array.size())
	var retval := []
	for x in range(n):
		var idx = indices.pick_random()
		retval.append(array[idx])
		indices.erase(idx)  # Remove the selected index to avoid replacement
	return retval

func select_random_and_remove(array):
	var index = index_random(array)
	var selection = array[index]
	array.remove_at(index)
	return selection

# Subtract all members in the used array from the unused array
# Then pick a random item from the unused array
func select_random_or_remaining(used_array, unused_array):
	used_array = used_array.duplicate()
	unused_array = unused_array.duplicate()
	for item in used_array:
		if unused_array.has(item):
			unused_array.erase(item)
	if len(unused_array) == 0:
		return null
	return select_random(unused_array)

func shuffle(array: Array) -> Array:
	array.shuffle()
	return array
