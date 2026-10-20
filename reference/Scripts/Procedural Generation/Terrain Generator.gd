class_name TerrainGenerator

static func _is_ocean(altitude: float):
	return altitude < -0.5

const MAPGEN_OCEAN_MIN_ALTITUDE := -0.6
const MAPGEN_ROCKY_MIN_ALTITUDE := 0.8
const ALTITUDE_ONLY_MAP := false
static func _get_tile_type(alt_noise: FastNoiseLite, temp_noise: FastNoiseLite, \
	rain_noise: FastNoiseLite, y: float, x: float) -> ENUMS.TILE_TYPE:
	var altitude := alt_noise.get_noise_2d(x, y)
	var temp := temp_noise.get_noise_2d(x, y)
	var rainfall := rain_noise.get_noise_2d(x, y)
	
	if ALTITUDE_ONLY_MAP:
		if altitude > 0.7:
			return ENUMS.TILE_TYPE.MOUNTAIN
		if altitude > 0.4: 
			return ENUMS.TILE_TYPE.HILLS
		if not _is_ocean(altitude):
			return ENUMS.TILE_TYPE.PLAINS
		return ENUMS.TILE_TYPE.OCEAN
	
	if _is_ocean(altitude):
		return ENUMS.TILE_TYPE.OCEAN
	var cold := temp < 0
	var rainy := rainfall > 0.4
	var v_high := altitude > 0.7
	var high := altitude > 0.4
	if cold:
		if rainy:
			# Forest biome
			if v_high:
				return ENUMS.TILE_TYPE.MOUNTAIN
			return ENUMS.TILE_TYPE.FOREST
		else: # Dry
			# Plain biome
			if v_high:
				return ENUMS.TILE_TYPE.MOUNTAIN
			if high:
				return ENUMS.TILE_TYPE.HILLS
			return ENUMS.TILE_TYPE.PLAINS
	else: # Hot
		if rainy:
			# Swamp biome
			if v_high:
				return ENUMS.TILE_TYPE.HILLS
			return ENUMS.TILE_TYPE.SWAMP
		else: # Dry
			# Desert biome
			if v_high:
				return ENUMS.TILE_TYPE.DESERT_MOUNTAIN
			if high:
				return ENUMS.TILE_TYPE.DESERT_HILLS
			return ENUMS.TILE_TYPE.DESERT

static func _create_noise(freq: float) -> FastNoiseLite:
	var noise := FastNoiseLite.new()
	noise.frequency = freq
	noise.fractal_type = FastNoiseLite.FRACTAL_NONE
	noise.seed = randi()
	return noise

static func create_terrain(map_size: Vector2i) -> Array:
	var game_map = Numpy.zeros([map_size.y, map_size.x])
	
	# Generates values from -1 to 1
	const freq := 0.1
	var alt_noise := _create_noise(freq)
	var temp_noise := _create_noise(freq)
	var rain_noise := _create_noise(freq)
	
	for y in range(map_size.y):
		for x in range(map_size.x):
			game_map[y][x] = _get_tile_type(alt_noise, temp_noise, rain_noise, y, x)
	return game_map
