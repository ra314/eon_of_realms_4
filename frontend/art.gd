class_name Art
## Where each unit, building and map feature's art is, and the player colours.
##
## Unit and building art comes in three styles, as in the original game: Britons and Franks
## share the Briton art, Mongols and Saracens the Saracen art, and the Japanese have their own.
## Some units look the same in every style. Owners are told apart by the player colour of
## the frame, disc and HP badge.
##
## Unit portraits are transparent cut-outs, many of them flat-vector placeholders. Art painted on
## an opaque background would still be drawn as a framed token (see is_opaque).

const TILE := 64

const PLAYER_COLORS: Array[Color] = [
	Color("2f6fe0"), Color("f0a020"), Color("9a3fc8"), Color("d03a2f"),
]
const CIV_STYLES := {
	"BRITONS": "Briton", "FRANKS": "Briton", "MONGOLS": "Saracen", "SARACENS": "Saracen",
	"JAPANESE": "Japanese",
}

## Units with no art of their own use the closest look-alike.
const UNIT_FALLBACK := {
	"DARK_RAM": "BATTERING_RAMS",
	"GENOESE_CROSSBOWMEN": "CROSSBOWMEN",
	"KNIGHTS_OF_THE_ROUND": "PALADINS",
	"DOPPLEHANDERS": "DOUBLE_HANDED_SWORDSMEN",
	"MONS_MEG": "BOMBARD_CANNONS",
	"SWISS_PIKEMEN": "ELITE_PIKEMEN",
	"WAR_WOLF": "TREBUCHET",
	"WELSH_BOWMEN": "ELITE_LONGBOWMEN",
}

const TERRAIN_DISPLAY := {
	"PLAINS": "Plains", "DESERT": "Desert", "MOUNTAIN": "Mountain", "HILLS": "Hills",
	"FOREST": "Forest", "SWAMP": "Swamp", "OCEAN": "Ocean", "RIVER": "River", "FORD": "Ford",
	"PLAINS_ROAD": "Plains_Road", "DESERT_ROAD": "Desert_Road", "HILLS_ROAD": "Plains_Road",
	"MOUNTAIN_ROAD": "Plains_Road", "BRIDGE": "Bridge", "DESERT_HILLS": "Desert_Hills",
	"DESERT_MOUNTAIN": "Desert_Mountain", "CHASM": "Mountain",
}

static var _cache := {}
static var _used := {}


static func tex(path: String) -> Texture2D:
	if not _cache.has(path):
		_cache[path] = load(path) if ResourceLoader.exists(path) else null
	return _cache[path]


## `"MEN_AT_ARMS"` → `"Men_At_Arms"`, the file naming.
static func file_name(id: String) -> String:
	var words := PackedStringArray()
	for w in id.split("_"):
		words.append(w.capitalize())
	return "_".join(words)


static func player_color(player: int) -> Color:
	return PLAYER_COLORS[player % PLAYER_COLORS.size()]


## A civ-specific file if there is one, else the shared one.
static func _styled(base: String, civ: String) -> Texture2D:
	var t := tex(base + "_" + CIV_STYLES.get(civ, "Briton") + ".png")
	return t if t != null else tex(base + ".png")


static func unit_texture(kind: String, civ: String) -> Texture2D:
	kind = UNIT_FALLBACK.get(kind, kind)
	return _styled("res://Assets/Units/Sprites/" + file_name(kind), civ)


## The unit's animations (Idle, Attack, and Build for Villagers), if it has a sheet in its style.
static func unit_frames(kind: String, civ: String) -> SpriteFrames:
	kind = UNIT_FALLBACK.get(kind, kind)
	var base := "res://Assets/Units/Animations/" + file_name(kind)
	for path in [base + "_" + CIV_STYLES.get(civ, "Briton") + ".tres", base + ".tres"]:
		if not _cache.has(path):
			_cache[path] = load(path) if ResourceLoader.exists(path) else null
		if _cache[path] is SpriteFrames:
			return _cache[path]
	return null


static func building_texture(kind: String, civ: String, complete: bool) -> Texture2D:
	if not complete:
		match kind:
			"FARM": return tex("res://Assets/Buildings/Progress_Farm.png")
			"CASTLE", "WONDER": return tex("res://Assets/Buildings/Progress_Castle.png")
			_: return tex("res://Assets/Buildings/Progress_Building.png")
	return _styled("res://Assets/Buildings/" + file_name(kind), civ)


static func terrain_display(terrain: String) -> Texture2D:
	return tex("res://Assets/UI/Display_Tile_%s.png" % TERRAIN_DISPLAY.get(terrain, "Plains"))


static func feature_texture(kind: String) -> Texture2D:
	match kind:
		"Wheat": return tex("res://Assets/Resources/Resource_Food.png")
		"GoldDeposit": return tex("res://Assets/Resources/Resource_Gold.png")
		"Goat": return tex("res://Assets/Resources/Resource_Goat.png")
		"Coin": return tex("res://Assets/Resources/Resource_Coins.png")
		"Relic": return tex("res://Assets/Resources/Resource_Relic.png")
		"Ruins": return tex("res://Assets/Resources/Resource_Ruins.png")
		"Flag": return tex("res://Assets/Other/Combatant_Flag_Surrender.png")
	return null


static func icon(name: String) -> Texture2D:
	return tex("res://Assets/UI/Icon_%s.png" % name)


## A veteran ribbon (REQUIREMENTS.md §7.7).
static func ribbon_texture() -> Texture2D:
	return tex("res://Assets/UI/Unit_Ribbon.png")


## The part of a texture that is not transparent, so sprites with wide margins can be fitted to
## a tile by their figure.
static func used_rect(t: Texture2D) -> Rect2:
	return _image_info(t)[0]


## True for art painted on an opaque background (most unit portraits), which is drawn as a
## framed token rather than a figure on the terrain.
static func is_opaque(t: Texture2D) -> bool:
	return _image_info(t)[1]


static func _image_info(t: Texture2D) -> Array:
	if not _used.has(t):
		var img := t.get_image()
		var r := Rect2(Vector2.ZERO, t.get_size())
		var opaque := false
		if img != null:
			if img.is_compressed():
				img.decompress()
			var u := img.get_used_rect()
			if u.has_area():
				r = Rect2(u)
			opaque = img.get_pixel(1, 1).a > 0.8 and img.get_pixel(img.get_width() - 2, 1).a > 0.8
		_used[t] = [r, opaque]
	return _used[t]
