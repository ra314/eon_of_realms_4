extends Node
## Autoload: the one `GameEngine` (the Rust engine, through aok-gdext) and scene changes.
##
## The engine speaks JSON. These wrappers parse it, so the rest of the frontend works with
## Dictionaries and Arrays. Every action the engine offers carries the exact `command` to send
## back with `submit`; the frontend never builds game commands itself, except `EndTurn`.

const MENU_SCENE := "res://frontend/menu/menu.tscn"
const GAME_SCENE := "res://frontend/game/game.tscn"
const MAPS_DIR := "res://Maps"
const SAVES_DIR := "user://saves"

var engine: GameEngine = GameEngine.new()
var catalog: Dictionary = {}
var units_by_kind: Dictionary = {}
var buildings_by_kind: Dictionary = {}
var map_id := ""


func _ready() -> void:
	catalog = JSON.parse_string(engine.catalog())
	for u in catalog.units:
		units_by_kind[u.kind] = u
	for b in catalog.buildings:
		buildings_by_kind[b.kind] = b
	if "--autoplay" in OS.get_cmdline_user_args():
		add_child(preload("res://frontend/dev/autoplay.gd").new())


## Map ids (file names without extension) in `Maps/`.
func list_maps() -> PackedStringArray:
	var out := PackedStringArray()
	for f in DirAccess.get_files_at(MAPS_DIR):
		if f.ends_with(".txt"):
			out.append(f.get_basename())
	out.sort()
	return out


func map_text(id: String) -> String:
	return FileAccess.get_file_as_string("%s/%s.txt" % [MAPS_DIR, id])


## Starts a match. `config` is a `MatchConfig` as a Dictionary; `text` is the map file, read from
## `Maps/` when empty. Returns "" or the error.
func start_match(config: Dictionary, id: String, text := "") -> String:
	if text == "":
		text = map_text(id)
	var r: Dictionary = JSON.parse_string(engine.new_match(JSON.stringify(config), id, text))
	if not r.ok:
		return r.error
	map_id = id
	get_tree().change_scene_to_file(GAME_SCENE)
	return ""


## A procedural map: {ok, error, id, text}.
func generate_map(seed: int, width: int, height: int, players: int, style: String,
		roads: bool) -> Dictionary:
	return JSON.parse_string(engine.generate_map(seed, width, height, players, style, roads))


func submit(command) -> Dictionary:
	return JSON.parse_string(engine.submit_command(JSON.stringify(command)))


## A player's move, which `undo_move` can take back until their next command.
func submit_move(command) -> Dictionary:
	return JSON.parse_string(engine.submit_move(JSON.stringify(command)))


## Takes back the pending move; false if there was none.
func undo_move() -> bool:
	return engine.undo_move()


## Plays one command of the AI whose turn it is: {ok, error, events, ended}.
func ai_step() -> Dictionary:
	return JSON.parse_string(engine.ai_step())


func view(viewer: int) -> Dictionary:
	return JSON.parse_string(engine.get_view(viewer))


func terrain() -> Dictionary:
	return JSON.parse_string(engine.get_terrain())


func unit_actions(id: int) -> Dictionary:
	var r = JSON.parse_string(engine.get_unit_actions(id))
	return r if r is Dictionary else {}


func building_actions(id: int) -> Dictionary:
	var r = JSON.parse_string(engine.get_building_actions(id))
	return r if r is Dictionary else {}


func player_actions() -> Dictionary:
	return JSON.parse_string(engine.get_player_actions())


func save_game(slot: String) -> String:
	DirAccess.make_dir_recursive_absolute(SAVES_DIR)
	var f := FileAccess.open("%s/%s.aok" % [SAVES_DIR, slot], FileAccess.WRITE)
	if f == null:
		return error_string(FileAccess.get_open_error())
	f.store_buffer(engine.save_match())
	return ""


func list_saves() -> PackedStringArray:
	var out := PackedStringArray()
	for f in DirAccess.get_files_at(SAVES_DIR):
		if f.ends_with(".aok"):
			out.append(f.get_basename())
	return out


func load_game(slot: String) -> String:
	var bytes := FileAccess.get_file_as_bytes("%s/%s.aok" % [SAVES_DIR, slot])
	if bytes.is_empty():
		return "no save named %s" % slot
	var r: Dictionary = JSON.parse_string(engine.load_match(bytes))
	if not r.ok:
		return r.error
	get_tree().change_scene_to_file(GAME_SCENE)
	return ""


func goto_menu() -> void:
	get_tree().change_scene_to_file(MENU_SCENE)
