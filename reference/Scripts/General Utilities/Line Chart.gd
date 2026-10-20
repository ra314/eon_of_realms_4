class_name LineChart

static func init(data: Array) -> Panel:
	# Validate the data
	_validate_data(data)
	# Create the graph
	var graph: Panel = Panel.new()
	graph.size = Vector2(500, 500)
	# Determine bounds
	var x_max = data.map(func(row): return len(row)).max()
	var y_max = data.map(func(row): return row.max() if row.max()!=null else 0).max()
	var x_sep: int = floor(graph.size.x/x_max)
	var y_pixels_per_score: float = graph.size.y/y_max
	# Draw the lines
	var colors = [Color.BLACK, Color.WHITE, Color.RED, Color.BLUE, Color.GREEN]
	for j in range(len(data)):
		var row = data[j]
		var line: Line2D = Line2D.new()
		line.width = 3
		line.default_color = colors[j]
		for i in range(len(row)):
			var num = row[i]
			line.add_point(Vector2(x_sep*i,graph.size.y-floor(y_pixels_per_score*num)))
		graph.add_child(line)
	return graph

static func _validate_data(data: Array) -> void:
	assert(len(data)!=0, "data is empty")
	for row in data:
		assert(row is Array, "row is not an array")
		for num in row:
			assert(num is int or num is float, "data value is not numeric")
