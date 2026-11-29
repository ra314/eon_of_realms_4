extends Node
## Autoload: the one `GameEngine` (the Rust engine, through aok-gdext) and scene changes.
##
## The engine speaks JSON. These wrappers parse it, so the rest of the frontend works with
## Dictionaries and Arrays. Every action the engine offers carries the exact `command` to send
## back with `submit`; the frontend never builds game commands itself, except `EndTurn`.

const MENU_SCENE := "res://frontend/menu/menu.tscn"
const GAME_SCENE := "res://frontend/game/game.tscn"
const REPLAY_SCENE := "res://frontend/replay/replay.tscn"
const MAPS_DIR := "res://Maps"
const SAVES_DIR := "user://saves"
## Every match outside the tutorial, kept whether or not it was saved: rewritten with the whole
## log each time a turn passes (`autosave`), one file per match.
const AUTOSAVES_DIR := "user://autosaves"
const PROFILE_PATH := "user://profile.json"
const LESSONS_DIR := "res://frontend/tutorial/lessons"
## The port Claude seats are served on (ARCHITECTURE.md §14.13); AOK_CLAUDE_PORT overrides it.
## Claude Code's MCP server (`aok-claude mcp`, started from .mcp.json) connects to it.
const CLAUDE_PORT := 47474

## Online play (ARCHITECTURE.md §12): the host listens at the engine's fixed port
## (`engine.net_port()`), on every interface; players elsewhere join with its address.
## Hosting: the seats played from other machines (player indices). A save keeps them beside it.
var online_seats: Array = []
## Joined to another's match: the seat this machine plays; -1 otherwise.
var net_player := -1

var engine: GameEngine = GameEngine.new()
var catalog: Dictionary = {}
var units_by_kind: Dictionary = {}
var buildings_by_kind: Dictionary = {}
var map_id := ""
## The seats Claude plays through Claude Code (player indices). A save keeps them beside it.
var claude_seats: Array = []
## Trained checkpoints that can play a seat (ARCHITECTURE.md §14.14), from RL_MODELS: each
## {map, elo, file, max_rounds} and, for a map with fixed sides, `side` (1 or 2): that seat only.
## Only on the map each was trained for. A full-game model has `maps: "legacy"` instead of `map`:
## it plays every original map that has no model of its own, with `players` seats only, and
## `map_max_rounds` overrides `max_rounds` per map. `option_globals` (default false) and the
## other observation switches must match how it was trained.
const RL_MODELS := "res://Assets/rl_models/models.json"
var rl_models: Array = []
## The seats RL checkpoints play: [{player, model, max_rounds}] (`model` indexes `rl_models`;
## `max_rounds` is the model's round limit on this match's map). A save keeps them beside it.
var rl_seats: Array = []
## Each player's nickname, by player index ("" or missing for none). Not part of the game
## state: a save keeps them beside it (`.names.json`), and online the host shares them.
var player_names: Array = []
## The longest nickname kept (as `aok_engine::net::MAX_NAME_CHARS`).
const MAX_NAME_CHARS := 20
## The tutorial lesson being played (an entry of `engine.lessons()`, plus "advisor": bool), or
## empty. Design Docs/TUTORIAL.md.
var lesson := {}
## The player's profile (TUTORIAL.md §7.5): lessons completed, the genre answer, brief mode and
## advisor tips.
var profile := {}
## This morning in a lesson: the save and the advisor's progress, for "Retry from this morning".
var morning := {}
## This match's file in AUTOSAVES_DIR (without .aok), or "" for none (a lesson).
var autosave_slot := ""
## The replay being watched (REQUIREMENTS.md §16.7): {path, name, length, turns, seats}, where
## `seats` labels each player (RL checkpoints and Claude seats from the files beside the save).
var replay := {}


func _ready() -> void:
	Controls.install()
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
	# `-- --replay=PATH`: open a save file straight in the replay viewer.
	for a in OS.get_cmdline_user_args():
		if a.begins_with("--replay="):
			var path := a.trim_prefix("--replay=")
			(func():
				var err := open_replay(path)
				if err != "":
					push_error("replay %s: %s" % [path, err])).call_deferred()


## A menu key with nothing focused (a screen just opened, or the mouse was used): focus the top
## screen's first control, so menus work from the keyboard or a controller. The match screen
## keeps those keys for its map cursor while no overlay is open.
func _unhandled_input(event: InputEvent) -> void:
	if get_viewport().gui_get_focus_owner() != null:
		return
	var nav := false
	for a in ["ui_up", "ui_down", "ui_left", "ui_right", "ui_accept", "ui_focus_next"]:
		if event.is_action_pressed(a):
			nav = true
	var scene := get_tree().current_scene
	if not nav or scene == null:
		return
	if scene.has_method("map_has_input") and scene.map_has_input():
		return
	if Controls.focus_top(scene):
		get_viewport().set_input_as_handled()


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
func start_match(config: Dictionary, id: String, text := "", claude := [], rl := [],
		online := [], names := []) -> String:
	if text == "":
		text = map_text(id)
	var r: Dictionary = JSON.parse_string(engine.new_match(JSON.stringify(config), id, text))
	if not r.ok:
		return r.error
	map_id = id
	claude_seats = claude.duplicate()
	rl_seats = rl.duplicate(true)
	_clear_online()
	online_seats = online.duplicate()
	player_names = names.map(clean_name)
	lesson = {}
	morning = {}
	autosave_slot = _new_autosave_slot()
	var err := _host_claude()
	if err == "":
		err = _host_rl()
	if err == "":
		err = _host_online()
	if err != "":
		return err
	get_tree().change_scene_to_file(GAME_SCENE)
	return ""


## The checkpoints on `map` for seat `seat` (0-based) in a `players`-seat match (indices into
## `rl_models`), weakest first: the map's own models, or else the full-game models if it is one
## of the original maps.
func rl_models_for(map: String, seat: int, players: int) -> Array:
	var out := []
	for i in rl_models.size():
		var side = rl_models[i].get("side")
		if rl_models[i].get("map") == map and (side == null or int(side) == seat + 1):
			out.append(i)
	if out.is_empty() and _is_legacy(map):
		for i in rl_models.size():
			var m: Dictionary = rl_models[i]
			if m.get("maps") == "legacy" and int(m.get("players", players)) == players:
				out.append(i)
	out.sort_custom(func(a, b): return rl_models[a].elo < rl_models[b].elo)
	return out


func _is_legacy(map: String) -> bool:
	var data = JSON.parse_string(map_text(map))
	return data is Dictionary and data.get("is_legacy", false)


## Checkpoint `i`'s round limit on `map`.
func rl_max_rounds(i: int, map: String) -> int:
	var m: Dictionary = rl_models[i]
	return int(m.get("map_max_rounds", {}).get(map, m.max_rounds))


## The label of checkpoint `i`, e.g. "RL Agincourt 1831", "RL Hannibals Crossing Elephants 1600"
## or "RL Full game 1718".
func rl_label(i: int) -> String:
	var m: Dictionary = rl_models[i]
	var side: String = (" " + String(m.side_name)) if m.has("side_name") else ""
	var name: String = m.get("name", String(m.get("map", "")).capitalize())
	return "RL %s%s %d" % [name, side, int(m.elo)]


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
			"max_rounds": int(s.get("max_rounds", m.max_rounds)),
			"option_globals": bool(m.get("option_globals", false)),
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
	_clear_online()
	player_names = []
	autosave_slot = ""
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


## Keeps the pending move without ending the unit's turn: {ok, error, events}.
func keep_move() -> Dictionary:
	return JSON.parse_string(engine.keep_move())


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
	return _write_save(SAVES_DIR, slot)


## Rewrites this match's autosave with the whole log so far. Called each time a turn passes.
## Dev runs (--autoplay) keep none unless --autosave is given.
func autosave() -> void:
	var args := OS.get_cmdline_user_args()
	if autosave_slot == "" or ("--autoplay" in args and not "--autosave" in args):
		return
	var err := _write_save(AUTOSAVES_DIR, autosave_slot)
	if err != "":
		push_warning("autosave failed: " + err)


func _new_autosave_slot() -> String:
	return "%s_%s" % [map_id if map_id != "" else "game",
		Time.get_datetime_string_from_system().replace(":", "-")]


## The match's log as `dir/slot.aok`, with the Claude and RL seats beside it.
func _write_save(dir: String, slot: String) -> String:
	DirAccess.make_dir_recursive_absolute(dir)
	var f := FileAccess.open("%s/%s.aok" % [dir, slot], FileAccess.WRITE)
	if f == null:
		return error_string(FileAccess.get_open_error())
	f.store_buffer(engine.save_match())
	f.close()
	# Which seats Claude plays is the frontend's to know: kept beside the save.
	var seats_path := "%s/%s.claude.json" % [dir, slot]
	if claude_seats.is_empty():
		if FileAccess.file_exists(seats_path):
			DirAccess.remove_absolute(seats_path)
	else:
		var c := FileAccess.open(seats_path, FileAccess.WRITE)
		if c != null:
			c.store_string(JSON.stringify(claude_seats))
	_write_seats("%s/%s.online.json" % [dir, slot], online_seats)
	_write_seats("%s/%s.names.json" % [dir, slot],
		player_names if player_names.any(func(n): return n != "") else [])
	var rl_path := "%s/%s.rl.json" % [dir, slot]
	if rl_seats.is_empty():
		if FileAccess.file_exists(rl_path):
			DirAccess.remove_absolute(rl_path)
	else:
		# By file and Elo, not index: models.json may change between saves.
		var saved := rl_seats.map(func(s): return {"player": s.player,
			"file": rl_models[int(s.model)].file, "elo": rl_models[int(s.model)].elo,
			"max_rounds": s.get("max_rounds", rl_models[int(s.model)].max_rounds)})
		var c := FileAccess.open(rl_path, FileAccess.WRITE)
		if c != null:
			c.store_string(JSON.stringify(saved))
	return ""


## Player indices `seats` in the file `path`, or no file when there are none.
func _write_seats(path: String, seats: Array) -> void:
	if seats.is_empty():
		if FileAccess.file_exists(path):
			DirAccess.remove_absolute(path)
		return
	var f := FileAccess.open(path, FileAccess.WRITE)
	if f != null:
		f.store_string(JSON.stringify(seats))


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
	return _load_bytes(bytes, "%s/%s" % [SAVES_DIR, slot], _map_of(slot))


## Saves are named <map>_day<N>_<time>, autosaves <map>_<date>T<time>: the map, for naming
## later saves of the match.
func _map_of(slot: String) -> String:
	var re := RegEx.create_from_string("(_day\\d+.*|_\\d{4}-\\d\\d-\\d\\dT.*)$")
	return re.sub(slot, "")


## The Claude seats (player indices) kept beside the save at `base` (its path without .aok).
func _claude_seats_of(base: String) -> Array:
	return _seats_beside(base, ".claude.json")


## The nicknames kept beside the save at `base` (by player index), if any.
func names_beside(base: String) -> Array:
	var path := base + ".names.json"
	if not FileAccess.file_exists(path):
		return []
	var names = JSON.parse_string(FileAccess.get_file_as_string(path))
	return names.map(func(n): return clean_name(str(n))) if names is Array else []


## A nickname as kept: one line, trimmed, at most MAX_NAME_CHARS characters.
static func clean_name(name) -> String:
	var n := str(name).replace("\n", " ").replace("\r", " ").replace("\t", " ").strip_edges()
	return n.left(MAX_NAME_CHARS).strip_edges()


## How player `p` is called: their nickname, or "Player N".
func display_name(p: int, names := player_names) -> String:
	if p >= 0 and p < names.size() and str(names[p]) != "":
		return str(names[p])
	return "Player %d" % (p + 1)


## Player indices kept in the file `base` + `suffix`, if there is one.
func _seats_beside(base: String, suffix: String) -> Array:
	var out := []
	var seats_path := base + suffix
	if FileAccess.file_exists(seats_path):
		var seats = JSON.parse_string(FileAccess.get_file_as_string(seats_path))
		if seats is Array:
			for p in seats:
				out.append(int(p))
	return out


## The RL seats kept beside the save at `base`: [{player, model, max_rounds}], for the
## checkpoints still in models.json; and the saved entries themselves as `saved`.
func _rl_seats_of(base: String) -> Dictionary:
	var out := []
	var saved := []
	var rl_path := base + ".rl.json"
	if FileAccess.file_exists(rl_path):
		var rl = JSON.parse_string(FileAccess.get_file_as_string(rl_path))
		if rl is Array:
			for s in rl:
				if not s is Dictionary:
					continue
				saved.append(s)
				for i in rl_models.size():
					if rl_models[i].file == s.get("file") \
							and int(rl_models[i].elo) == int(s.get("elo", -1)):
						out.append({"player": int(s.player), "model": i,
							"max_rounds": int(s.get("max_rounds", rl_models[i].max_rounds))})
						break
	return {"seats": out, "saved": saved}


## Loads a save's log as the live match, with the seats kept beside `base`, and opens it.
func _load_bytes(bytes: PackedByteArray, base: String, map: String) -> String:
	var r: Dictionary = JSON.parse_string(engine.load_match(bytes))
	if not r.ok:
		return r.error
	lesson = {}
	morning = {}
	map_id = map
	# A new autosave: the loaded log, carried on from here.
	autosave_slot = _new_autosave_slot()
	claude_seats = _claude_seats_of(base)
	rl_seats = _rl_seats_of(base).seats
	_clear_online()
	online_seats = _seats_beside(base, ".online.json")
	player_names = names_beside(base)
	var err := _host_claude()
	if err == "":
		err = _host_rl()
	if err == "":
		err = _host_online()
	if err != "":
		return err
	get_tree().change_scene_to_file(GAME_SCENE)
	return ""


## Every save and autosave, newest first: [{name, path, autosave}].
func list_replays() -> Array:
	var out := []
	for dir in [SAVES_DIR, AUTOSAVES_DIR]:
		for f in DirAccess.get_files_at(dir):
			if f.ends_with(".aok"):
				var path: String = "%s/%s" % [dir, f]
				out.append({"name": f.get_basename(), "path": path, "autosave": dir == AUTOSAVES_DIR,
					"time": FileAccess.get_modified_time(path)})
	out.sort_custom(func(a, b): return a.time > b.time)
	return out


## Opens the save file at `path` (`.aok`, any folder) in the replay viewer.
func open_replay(path: String) -> String:
	var bytes := FileAccess.get_file_as_bytes(path)
	if bytes.is_empty():
		return "cannot read %s" % path
	var r: Dictionary = JSON.parse_string(engine.replay_open(bytes))
	if not r.ok:
		return str(r.error)
	var base := path.trim_suffix(".aok")
	var seats := {}
	for s in _rl_seats_of(base).saved:
		seats[int(s.player)] = "RL %d" % int(s.get("elo", 0))
	for p in _claude_seats_of(base):
		seats[int(p)] = "Claude"
	for p in _seats_beside(base, ".online.json"):
		seats[int(p)] = "Online"
	replay = {"path": path, "base": base, "name": path.get_file().get_basename(),
		"length": int(r.length), "turns": r.turns, "seats": seats, "names": names_beside(base),
		"saved": int(r.saved), "stopped": r.stopped}
	get_tree().change_scene_to_file(REPLAY_SCENE)
	return ""


## Leaves the replay for a live match from the point it shows, with the save's seats.
func branch_replay() -> String:
	var bytes := engine.replay_branch()
	var base: String = replay.base
	var map := _map_of(replay.name)
	close_replay()
	return _load_bytes(bytes, base, map)


func close_replay() -> void:
	engine.replay_close()
	replay = {}


func goto_menu() -> void:
	close_replay()
	engine.claude_stop()
	engine.rl_stop()
	engine.net_stop()
	claude_seats = []
	rl_seats = []
	_clear_online()
	player_names = []
	lesson = {}
	morning = {}
	autosave_slot = ""
	get_tree().change_scene_to_file(MENU_SCENE)


## The menu with the tutorial screen open.
func goto_tutorial() -> void:
	goto_menu()
	open_tutorial = true


## Set by `goto_tutorial`; the menu opens the tutorial screen and clears it.
var open_tutorial := false


# --- Online play --------------------------------------------------------------------------------

func _clear_online() -> void:
	online_seats = []
	net_player = -1


## Hosts the match for `online_seats`. Returns "" or the error.
func _host_online() -> String:
	if online_seats.is_empty():
		return ""
	var r: Dictionary = JSON.parse_string(engine.net_host(PackedInt64Array(online_seats),
		PackedStringArray(player_names.map(str))))
	if not r.ok:
		return "Cannot host the online game: %s" % r.error
	return ""


## Joins the match hosted at `address` as `name` ("" for none), and opens it. Returns "" or the
## error. The host sends every player's nickname once joined (`net_poll`'s `names`).
func join_online(address: String, name := "") -> String:
	var r: Dictionary = JSON.parse_string(engine.net_join(address, clean_name(name)))
	if not r.ok:
		return "Cannot join: %s" % r.error
	map_id = ""
	claude_seats = []
	rl_seats = []
	_clear_online()
	net_player = int(r.player)
	player_names = []
	lesson = {}
	morning = {}
	# The host keeps the match's save.
	autosave_slot = ""
	get_tree().change_scene_to_file(GAME_SCENE)
	return ""


## Whether this machine hosts the match for players elsewhere.
func is_hosting() -> bool:
	return net_player < 0 and not online_seats.is_empty()


## Whether this match is played with other machines.
func is_online() -> bool:
	return net_player >= 0 or not online_seats.is_empty()


## Whether `player` is played on another machine.
func is_remote_seat(player: int) -> bool:
	if net_player >= 0:
		return player != net_player
	return online_seats.has(player)


## Serves the other machines; once per frame on the match screen: {events, log, connected,
## resynced, lost}.
func net_poll() -> Dictionary:
	var r: Dictionary = JSON.parse_string(engine.net_poll())
	if r.get("names") is Array:
		player_names = r.names.map(clean_name)
	return r


## How to join this hosted match, in words.
func join_hint() -> String:
	return "Port %d." % engine.net_port()
