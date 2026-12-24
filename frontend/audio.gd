extends Node
## Music and unit voices (autoload "Audio"). The clips are ripped from the original DS game's
## sound archive (ROM file ece1ed58, an SDAT of named streams) into Assets/Audio:
##
## - Music/: each civilization's in-match music is a set of segments (BRITISH_1..5, …) that
##   play one after another and loop, like one long track. FRONTEND is the menu music,
##   MISSION_WIN / MISSION_LOSE play once when a match ends.
## - Voices/: the units' answers to select, move and attack. The file names are the original's:
##   civ prefix (A Saracens, B Britons, FF Franks, J Japanese, M Mongols), then the speaker
##   (VMM military, VM villager man, VF villager woman, PM monk, K hero), then the order
##   (S select, M move, A attack); SCORP / TREBBRTH answer for siege.
## - Effects/: ENEMWARN, the original's warning when a town or mill is captured (its
##   TownCaptureEvent, sound group 123 of ROM file d5bb9c92); HEAL for its MonkHealEvent, and
##   CONVERT1 or ARTLOST for a MonkConvertEvent that worked or failed (groups 124, 126, 125).
##
## Music and Effects are audio buses whose volumes the Game Menu sets (`add_volume_sliders`);
## they are kept in user://audio.cfg.

const MUSIC_DIR := "res://Assets/Audio/Music/"
const VOICE_DIR := "res://Assets/Audio/Voices/"
const EFFECT_DIR := "res://Assets/Audio/Effects/"
const MUSIC_DB := -6.0
const VOICE_DB := 0.0

## Civ → its music segments, in play order.
const CIV_MUSIC := {
	"BRITONS": ["BRITISH_1", "BRITISH_2", "BRITISH_3", "BRITISH_4", "BRITISH_5"],
	"FRANKS": ["FRENCH_1", "FRENCH_2", "FRENCH_3", "FRENCH_4"],
	"MONGOLS": ["MONGOL_1", "MONGOL_2", "MONGOL_3", "MONGOL_4", "MONGOL_5"],
	"SARACENS": ["SARACEN_1", "SARACEN_2", "SARACEN_3", "SARACEN_4"],
	"JAPANESE": ["JAPANESE_1", "JAPANESE_2", "JAPANESE_3", "JAPANESE_4"],
}

## Civ → speaker → order → the clips to pick from, as the original's sound table has them
## (ROM file d5bb9c92: per civ, six speakers × select / move / attack; the original
## reuses clips where a civ has no line of its own, e.g. Joan speaks as a Frankish villager
## woman, Briton heroes as Briton soldiers). Siege answers with machine sounds, not a voice.
const VOICES := {
	"BRITONS": {
		"military": {"select": ["BVMMS2"], "move": ["BVMMM3"], "attack": ["BVMMA4"]},
		"siege": {"select": ["SCORP"], "move": ["TREBBRTH"]},
		"monk": {"select": ["BPMS3"], "move": ["BPMM1"], "attack": ["BVMMM2"]},
		"hero": {"select": ["BVMMS2"], "move": ["BVMMM3"], "attack": ["BVMMA4"]},
		"villager_m": {"select": ["BVMS3"], "move": ["BVMM1"], "attack": ["BVMA"]},
		"villager_f": {"select": ["BVFS3"], "move": ["BVFM1"], "attack": ["BVFA"]},
	},
	"FRANKS": {
		"military": {"select": ["FFVMMS2"], "move": ["FFVMMM3"], "attack": ["FFVMMA5", "FFVMMA6"]},
		"siege": {"select": ["SCORP"], "move": ["TREBBRTH"]},
		"monk": {"select": ["FFPMS3"], "move": ["FFPMM1"], "attack": ["FFVMMA5", "FFVMMA6"]},
		"hero": {"select": ["FFVFS3"], "move": ["FFVFM1"], "attack": ["FFVFA"]},
		"villager_m": {"select": ["FFVMS3"], "move": ["FFVMM1"], "attack": ["FFVMA"]},
		"villager_f": {"select": ["FFVFS3"], "move": ["FFVFM1"], "attack": ["FFVFA"]},
	},
	"JAPANESE": {
		"military": {"select": ["JVMMS2"], "move": ["JVMMM3"], "attack": ["JVMMA4", "JVMMA5", "JVMMA1"]},
		"siege": {"select": ["SCORP"], "move": ["TREBBRTH"]},
		"monk": {"select": ["JPMS3"], "move": ["JPMM1"], "attack": ["JVMMA4", "JVMMA5", "JVMMA1"]},
		"hero": {"select": ["JKS3"], "move": ["JKM1"], "attack": ["JVMMA4", "JVMMA5", "JVMMA1"]},
		"villager_m": {"select": ["JVMS3"], "move": ["JVMM1"], "attack": ["JVMA"]},
		"villager_f": {"select": ["JVFS3"], "move": ["JVFM1"], "attack": ["JVFA"]},
	},
	"MONGOLS": {
		"military": {"select": ["MVMMS2"], "move": ["MVMMM3"], "attack": ["MVMMY1"]},
		"siege": {"select": ["SCORP"], "move": ["TREBBRTH"]},
		"monk": {"select": ["MPMS3"], "move": ["MPMM1"], "attack": ["MVMMY1"]},
		"hero": {"select": ["MKS3"], "move": ["MKM1"], "attack": ["MVMMY1"]},
		"villager_m": {"select": ["MVMS3"], "move": ["MVMM1"], "attack": ["MVMMY1"]},
		"villager_f": {"select": ["MVFS3"], "move": ["MVFM1"], "attack": ["MVMMY1"]},
	},
	"SARACENS": {
		"military": {"select": ["AVMMS2"], "move": ["AVMMM3"], "attack": ["AVMMA4"]},
		"siege": {"select": ["SCORP"], "move": ["TREBBRTH"]},
		"monk": {"select": ["APMS1"], "move": ["APMM1"], "attack": ["AVMMA4"]},
		"hero": {"select": ["AKS3"], "move": ["AKM1"], "attack": ["AVMMA2"]},
		"villager_m": {"select": ["AVMS3"], "move": ["AVMM1"], "attack": ["AVMMA4"]},
		"villager_f": {"select": ["AVFS3"], "move": ["AVFM1"], "attack": ["AVMMA4"]},
	},
}

const BUSES := ["Music", "Effects"]
const SETTINGS_PATH := "user://audio.cfg"

var _music := AudioStreamPlayer.new()
var _voice := AudioStreamPlayer.new()
var _effect := AudioStreamPlayer.new()
## What the music player is playing: "menu", a civ id, "win" or "lose".
var _key := ""
var _tracks: Array = []
var _index := 0
var _loop := true
var _cache := {}
var _categories := {}


func _ready() -> void:
	process_mode = Node.PROCESS_MODE_ALWAYS
	for bus in BUSES:
		if AudioServer.get_bus_index(bus) < 0:
			AudioServer.add_bus()
			AudioServer.set_bus_name(AudioServer.bus_count - 1, bus)
	_music.bus = "Music"
	_voice.bus = "Effects"
	_effect.bus = "Effects"
	_music.volume_db = MUSIC_DB
	_voice.volume_db = VOICE_DB
	var cfg := ConfigFile.new()
	cfg.load(SETTINGS_PATH)
	for bus in BUSES:
		_apply_volume(bus, float(cfg.get_value("volume", bus, 1.0)))
	add_child(_music)
	add_child(_voice)
	add_child(_effect)
	_music.finished.connect(_next_track)


func _exit_tree() -> void:
	_music.stream = null
	_voice.stream = null
	_effect.stream = null
	_cache.clear()


func play_menu() -> void:
	_play("menu", ["FRONTEND"], true)


## The civ's music, unless it is already playing.
func play_civ(civ: String) -> void:
	if CIV_MUSIC.has(civ):
		_play(civ, CIV_MUSIC[civ], true)


## The match is over: the victory or defeat tune, once.
func play_outcome(won: bool) -> void:
	_play("win" if won else "lose", ["MISSION_WIN" if won else "MISSION_LOSE"], false)


## A unit answers an order: `order` is "select", "move" or "attack". `unit` is a unit of the
## engine's view (kind, civ, id, is_hero).
func unit_voice(unit: Dictionary, order: String) -> void:
	var clips := _voice_clips(unit, order)
	if clips.is_empty():
		return
	var s = _load(VOICE_DIR + String(clips.pick_random()) + ".wav")
	if s:
		_voice.stream = s
		_voice.play()


## A town complex, or a mill's farms, changed hands.
func play_capture() -> void:
	_play_effect("ENEMWARN")


## A Monk healed a unit.
func play_heal() -> void:
	_play_effect("HEAL")


## A Monk tried to convert a unit.
func play_convert(success: bool) -> void:
	_play_effect("CONVERT1" if success else "ARTLOST")


func _play_effect(clip: String) -> void:
	var s = _load(EFFECT_DIR + clip + ".wav")
	if s:
		_effect.stream = s
		_effect.play()


func _voice_clips(unit: Dictionary, order: String) -> Array:
	var civ: Dictionary = VOICES.get(String(unit.get("civ", "")), {})
	if civ.is_empty():
		return []
	var speaker := "military"
	match _category(String(unit.get("kind", ""))):
		"Villager":
			# Villagers have no sex in the engine: half of them (by id) speak as women.
			speaker = "villager_f" if int(unit.get("id", 0)) % 2 == 1 else "villager_m"
		"Monk":
			speaker = "monk"
		"Siege":
			speaker = "siege"
	if unit.get("is_hero", false):
		speaker = "hero"
	return civ[speaker].get(order, [])


## The unit kind's `UnitCategory` from the catalog ("Infantry", "Siege", "Villager", …).
func _category(kind: String) -> String:
	if _categories.is_empty():
		for u in Session.catalog.get("units", []):
			_categories[String(u.kind)] = String(u.get("category", ""))
	return _categories.get(kind, "")


# --- Volume ------------------------------------------------------------------------------------

## 0..1 on the bus's slider.
func volume(bus: String) -> float:
	var i := AudioServer.get_bus_index(bus)
	if i < 0 or AudioServer.is_bus_mute(i):
		return 0.0
	return db_to_linear(AudioServer.get_bus_volume_db(i))


func set_volume(bus: String, value: float) -> void:
	_apply_volume(bus, value)
	var cfg := ConfigFile.new()
	cfg.load(SETTINGS_PATH)
	cfg.set_value("volume", bus, clampf(value, 0.0, 1.0))
	cfg.save(SETTINGS_PATH)


func _apply_volume(bus: String, value: float) -> void:
	var i := AudioServer.get_bus_index(bus)
	if i < 0:
		return
	value = clampf(value, 0.0, 1.0)
	AudioServer.set_bus_mute(i, value <= 0.0)
	AudioServer.set_bus_volume_db(i, linear_to_db(maxf(value, 0.0001)))


## "Music" and "Sound effects" sliders, each a row added to `parent`.
func add_volume_sliders(parent: Control) -> void:
	for row in [["Music", "Music"], ["Sound effects", "Effects"]]:
		var h := HBoxContainer.new()
		h.add_theme_constant_override("separation", 12)
		var l := Ui.label(row[0], 16)
		l.custom_minimum_size = Vector2(130, 0)
		h.add_child(l)
		var slider := HSlider.new()
		slider.min_value = 0.0
		slider.max_value = 1.0
		slider.step = 0.05
		slider.value = volume(row[1])
		slider.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		slider.size_flags_vertical = Control.SIZE_SHRINK_CENTER
		var pct := Ui.label("%d%%" % roundi(slider.value * 100), 16)
		pct.custom_minimum_size = Vector2(48, 0)
		pct.horizontal_alignment = HORIZONTAL_ALIGNMENT_RIGHT
		slider.value_changed.connect(func(v):
			set_volume(row[1], v)
			pct.text = "%d%%" % roundi(v * 100))
		h.add_child(slider)
		h.add_child(pct)
		parent.add_child(h)


func _play(key: String, tracks: Array, loop: bool) -> void:
	if key == _key:
		return
	_key = key
	_tracks = tracks
	_loop = loop
	_index = 0
	_start_track()


func _next_track() -> void:
	_index += 1
	if _index >= _tracks.size():
		if not _loop:
			return
		_index = 0
	_start_track()


func _start_track() -> void:
	var s = _load(MUSIC_DIR + String(_tracks[_index]) + ".ogg")
	if s == null:
		_music.stop()
		return
	_music.stream = s
	_music.play()


func _load(path: String):
	if not _cache.has(path):
		_cache[path] = load(path) if ResourceLoader.exists(path) else null
	return _cache[path]
