extends Node
class_name MapGenerator

var recent_roadless_map : Dictionary = {}
func create_map(map_size: Vector2i) -> Dictionary:
	var map_JSON = {"map_size": map_size, "spawn_positions": []}
	var loop_counter := 0
	while len(map_JSON["spawn_positions"]) == 0:
		map_JSON["game_map"] = TerrainGenerator.create_terrain(map_JSON["map_size"])
		map_JSON["resources"] = ResourceGenerator.create_resources(map_JSON["game_map"], map_JSON["map_size"], false)
		map_JSON["spawn_positions"] = SpawnGenerator.create_spawns(map_JSON["game_map"], map_JSON["map_size"], map_JSON["resources"], false)
		loop_counter += 1
		# Safety break
		if loop_counter > 100:
			printerr("Could not find suitable spawns after 100 iterations.")
			break
	
	# Provided so that a preview of the map before roads are added are shown
	recent_roadless_map = map_JSON.duplicate()
	slime_animation_data.clear()
	RoadGenerator.create_roads(self, map_JSON["game_map"], map_JSON["map_size"], map_JSON["resources"], RoadGenerator.STRAT.SLIME_MOULD)
	map_JSON["description"] = ""
	map_JSON["is_legacy"] = false
	return map_JSON

# The top level array contains data for every "frame" of the animation.
# Each value in the array is a 2-tuple. 
# First value is an array of Vector2i containing slime locations.
# Second value is a 2d array containing slime deposition strength at each tile.
var slime_animation_data: Array[Array] = []
# Called when the SlimeMould class outputs road tiles for a given iteration
func _on_road_draw(slimes: Array, depositions: Array) -> void:
	slime_animation_data.append([slimes, depositions])
