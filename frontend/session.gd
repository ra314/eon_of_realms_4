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
const PROFILE_PATH := "user://profile.json"
const LESSONS_DIR := "res://frontend/tutorial/lessons"
## The port Claude seats are served on (ARCHITECTURE.md §14.13); AOK_CLAUDE_PORT overrides it.
## Claude Code's MCP server (`aok-claude mcp`, started from .mcp.json) connects to it.
const CLAUDE_PORT := 47474

var engine: GameEngine = GameEngine.new()
var catalog: Dictionary = {}
var units_by_kind: Dictionary = {}
var buildings_by_kind: Dictionary = {}
var map_id := ""
## The seats Claude plays through Claude Code (player indices). A save keeps them beside it.
var claude_seats: Array = []
## Trained checkpoints that can play a seat (ARCHITECTURE.md §14.14), from RL_MODELS: each
## {map, elo, file, max_rounds} and, for a map with fixed sides, `side` (1 or 2): that seat only.
## Only on the map each was trained for.
const RL_MODELS := "res://Assets/rl_models/models.json"
var rl_models: Array = []
## The seats RL checkpoints play: [{player, model}] (`model` indexes `rl_models`). A save keeps
## them beside it.
var rl_seats: Array = []
## The tutorial lesson being played (an entry of `engine.lessons()`, plus "advisor": bool), or
## empty. Design Docs/TUTORIAL.md.
var lesson := {}
## The player's profile (TUTORIAL.md §7.5): lessons completed, the genre answer, brief mode and
## advisor tips.
var profile := {}
## This morning in a lesson: the save and the advisor's progress, for "Retry from this morning".
var morning := {}


func _ready() -> void:
	_load_profile()
	catalog = JSON.parse_string(engine.catalog())
	for u in catalog.units:
		units_by_kind[u.kind] = u
	for b in catalog.buildings:
		buildings_by_kind[b.kind] = b
	if FileAccess.file_exists(RL_MODELS):
		var m = JSON.parse_string(FileAccess.get_file_as_string(RL_MODELS))
		if m is Dictionary:
			rl_models = m.get("models", [])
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
## `Maps/` when empty; `claude` lists the seats Claude plays, `rl` the seats checkpoints play
## ([{player, model}]). Returns "" or the error.
func start_match(config: Dictionary, id: String, text := "", claude := [], rl := []) -> String:
	if text == "":
		text = map_text(id)
	var r: Dictionary = JSON.parse_string(engine.new_match(JSON.stringify(config), id, text))
	if not r.ok:
		return r.error
	map_id = id
	claude_seats = claude.duplicate()
	rl_seats = rl.duplicate(true)
	lesson = {}
	morning = {}
	var err := _host_claude()
	if err == "":
		err = _host_rl()
	if err != "":
		return err
	get_tree().change_scene_to_file(GAME_SCENE)
	return ""


## The checkpoints on `map` for seat `seat` (0-based) (indices into `rl_models`), weakest first.
func rl_models_for(map: String, seat: int) -> Array:
	var out := []
	for i in rl_models.size():
		var side = rl_models[i].get("side")
		if rl_models[i].map == map and (side == null or int(side) == seat + 1):
			out.append(i)
	out.sort_custom(func(a, b): return rl_models[a].elo < rl_models[b].elo)
	return out


## The label of checkpoint `i`, e.g. "RL Agincourt 1831" or "RL Hannibals Crossing Elephants 1600".
func rl_label(i: int) -> String:
	var m: Dictionary = rl_models[i]
	var side: String = (" " + String(m.side_name)) if m.has("side_name") else ""
	return "RL %s%s %d" % [String(m.map).capitalize(), side, int(m.elo)]


## Starts the Python sidecar that plays `rl_seats` (the project's .venv, on the GPU).
## Returns "" or the error.
func _host_rl() -> String:
	if rl_seats.is_empty():
		return ""
	var root := ProjectSettings.globalize_path("res://")
	var specs := []
	for s in rl_seats:
		var m: Dictionary = rl_models[int(s.model)]
		specs.append({
			"player": int(s.player),
			"model": ProjectSettings.globalize_path("res://Assets/rl_models/" + String(m.file)),
			"max_rounds": int(m.max_rounds),
		})
	var r: Dictionary = JSON.parse_string(engine.rl_host(root.path_join(".venv/bin/python"),
		root.path_join("aok-rl/python"), JSON.stringify(specs)))
	return "" if r.ok else "Cannot start the RL seats: %s" % r.error


func is_rl_seat(player: int) -> bool:
	return rl_seats.any(func(s): return int(s.player) == player)


# --- Tutorial ---------------------------------------------------------------------------------

## The tutorial lessons, in order: [{id, title, summary, map, objectives}].
func lessons() -> Array:
	return JSON.parse_string(engine.lessons())


## Starts lesson `id`; `advisor` false plays it as a plain scenario. Returns "" or the error.
func start_lesson(id: String, advisor := true) -> String:
	var found := {}
	for l in lessons():
		if l.id == id:
			found = l
	if found.is_empty():
		return "no lesson " + id
	var r: Dictionary = JSON.parse_string(engine.new_mission(id, randi(), map_text(found.map)))
	if not r.ok:
		return r.error
	map_id = found.map
	claude_seats = []
	rl_seats = []
	lesson = found.duplicate()
	lesson.advisor = advisor
	morning = {}
	get_tree().change_scene_to_file(GAME_SCENE)
	return ""


## The lesson's advisor script (frontend/tutorial/lessons/<id>.json): {"steps": [...]}.
func lesson_script(id: String) -> Dictionary:
	var path := "%s/%s.json" % [LESSONS_DIR, id]
	if not FileAccess.file_exists(path):
		return {}
	var s = JSON.parse_string(FileAccess.get_file_as_string(path))
	return s if s is Dictionary else {}


## The lesson after `id`, or "".
func next_lesson(id: String) -> String:
	var all := lessons()
	for i in all.size() - 1:
		if all[i].id == id:
			return all[i + 1].id
	return ""


func _load_profile() -> void:
	profile = {}
	if FileAccess.file_exists(PROFILE_PATH):
		var p = JSON.parse_string(FileAccess.get_file_as_string(PROFILE_PATH))
		if p is Dictionary:
			profile = p
	var t: Dictionary = profile.get("tutorial", {})
	for k in [["completed", []], ["tips_seen", []], ["tips_enabled", true], ["brief", false],
			["veteran", null], ["first_launch_done", false]]:
		if not t.has(k[0]):
			t[k[0]] = k[1]
	profile.tutorial = t


func save_profile() -> void:
	var f := FileAccess.open(PROFILE_PATH, FileAccess.WRITE)
	if f != null:
		f.store_string(JSON.stringify(profile, "\t"))


## The tutorial part of the profile; change it, then `save_profile`.
func tutorial() -> Dictionary:
	return profile.tutorial


func mark_lesson_done(id: String) -> void:
	var done: Array = tutorial().completed
	if not done.has(id):
		done.append(id)
	# Finishing the core lessons turns the tips off by default (TUTORIAL.md §6).
	if id == "05_new_age" and not tutorial().has("tips_chosen"):
		tutorial().tips_enabled = false
	save_profile()


## Serves `claude_seats` to Claude Code. Returns "" or the error.
func _host_claude() -> String:
	if claude_seats.is_empty():
		return ""
	var port := CLAUDE_PORT
	var env := OS.get_environment("AOK_CLAUDE_PORT")
	if env.is_valid_int():
		port = env.to_int()
	var r: Dictionary = JSON.parse_string(engine.claude_host(port, PackedInt64Array(claude_seats)))
	return "" if r.ok else "Cannot serve the Claude seat: %s" % r.error


func is_claude_seat(player: int) -> bool:
	return claude_seats.has(player)


## Serves Claude Code's requests; once per frame on the match screen: {events, said, log,
## connected}.
func claude_poll() -> Dictionary:
	return JSON.parse_string(engine.claude_poll())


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
	# Which seats Claude plays is the frontend's to know: kept beside the save.
	var seats_path := "%s/%s.claude.json" % [SAVES_DIR, slot]
	if claude_seats.is_empty():
		if FileAccess.file_exists(seats_path):
			DirAccess.remove_absolute(seats_path)
	else:
		var c := FileAccess.open(seats_path, FileAccess.WRITE)
		if c != null:
			c.store_string(JSON.stringify(claude_seats))
	var rl_path := "%s/%s.rl.json" % [SAVES_DIR, slot]
	if rl_seats.is_empty():
		if FileAccess.file_exists(rl_path):
			DirAccess.remove_absolute(rl_path)
	else:
		# By file and Elo, not index: models.json may change between saves.
		var saved := rl_seats.map(func(s): return {"player": s.player,
			"file": rl_models[int(s.model)].file, "elo": rl_models[int(s.model)].elo})
		var c := FileAccess.open(rl_path, FileAccess.WRITE)
		if c != null:
			c.store_string(JSON.stringify(saved))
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
	claude_seats = []
	lesson = {}
	morning = {}
	var seats_path := "%s/%s.claude.json" % [SAVES_DIR, slot]
	if FileAccess.file_exists(seats_path):
		var seats = JSON.parse_string(FileAccess.get_file_as_string(seats_path))
		if seats is Array:
			for p in seats:
				claude_seats.append(int(p))
	rl_seats = []
	var rl_path := "%s/%s.rl.json" % [SAVES_DIR, slot]
	if FileAccess.file_exists(rl_path):
		var rl = JSON.parse_string(FileAccess.get_file_as_string(rl_path))
		if rl is Array:
			for s in rl:
				for i in rl_models.size():
					if s is Dictionary and rl_models[i].file == s.get("file") \
							and int(rl_models[i].elo) == int(s.get("elo", -1)):
						rl_seats.append({"player": int(s.player), "model": i})
						break
	var err := _host_claude()
	if err == "":
		err = _host_rl()
	if err != "":
		return err
	get_tree().change_scene_to_file(GAME_SCENE)
	return ""


func goto_menu() -> void:
	engine.claude_stop()
	engine.rl_stop()
	claude_seats = []
	rl_seats = []
	lesson = {}
	morning = {}
	get_tree().change_scene_to_file(MENU_SCENE)


## The menu with the tutorial screen open.
func goto_tutorial() -> void:
	goto_menu()
	open_tutorial = true


## Set by `goto_tutorial`; the menu opens the tutorial screen and clears it.
var open_tutorial := false
