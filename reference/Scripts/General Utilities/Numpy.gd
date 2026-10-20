class_name Numpy

static func diff(array: Array) -> Array:
	var retval = []
	for i in range(len(array)-1):
		retval.append(array[i]-array[i+1])
	return retval

static func fill(value, size: int) -> Array:
	var retval = []
	retval.resize(size)
	retval.fill(value)
	return retval

# Accepts an array containing dimensions
static func zeros(array: Array):
	var retval = []
	if len(array) == 1:
		@warning_ignore("return_value_discarded")
		retval.resize(array[0])
		for i in range(array[0]):
			retval[i] = 0
	elif len(array) == 2:
		for i in range(array[0]):
			var row = []
			@warning_ignore("return_value_discarded")
			row.resize(array[1])
			for j in range(array[1]):
				row[j] = 0
			retval.append(row)
	else:
		printerr("This function can only handle 1 or 2 dimensions.")
		@warning_ignore("assert_always_false")
		assert(false)
	return retval

static func sum2d(array: Array):
	assert(len(array)==2)
	var retval = 0
	for row in array:
		for elem in row:
			retval += elem
	return retval

static func cartesian_product(arr1: Array, arr2: Array) -> Array:
	var retval := []
	for x in arr1:
		for y in arr2:
			retval.append([arr1[x],arr2[y]])
	return retval

static func upper_triangular(arr: Array) -> Array:
	var retval := []
	for i in range(len(arr)):
		for j in range(i+1, len(arr)):
			retval.append([arr[i],arr[j]])
	return retval
