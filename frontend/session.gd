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
## One folder per game: `game.json` ({map, started, from}), LATEST (the whole log, rewritten each
## time a turn passes), `day_DDD_pP` (kept at the end of each turn: day DDD, player P) and the
## player's own saves, `saved_dayDDD_<time>`. Each save has its seat files beside it.
const SAVES_DIR := "user://saves"
const LoadSeatsDialog := preload("res://frontend/menu/load_seats_dialog.gd")
const LATEST := "latest"
const PROFILE_PATH := "user://profile.json"
## In each game's folder: how long each computer player's turn took to compute, and each time a
## checkpoint that looks ahead planned its turn, or planned it again, and why.
const AI_TURNS_LOG := "ai_turns.jsonl"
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
## Active RL runtime summary for the HUD: {k: int, is_gpu: bool, accel: String, detail: String}.
var rl_runtime := {}
## Seats played otherwise than the match began, chosen when loading a save: [{player,
## personality, difficulty}], `personality` null for no AI (a person, Claude, a checkpoint or an
## online player), else the scripted AI that now plays it. The rules keep the match's own seats
## (`GameEngine.set_seat_ai`). A save keeps them beside it (`.control.json`).
var seat_control: Array = []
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
## This match's folder (a path in SAVES_DIR), or "" before anything is saved (a lesson, or a
## match joined online: the host keeps the saves).
var game_dir := ""
## Whether this match saves itself each turn (not in lessons or on an online client).
var autosaving := false
## The turn being played, as of the last autosave: its day and player, for its end-of-turn save.
var _turn_round := 0
var _turn_player := -1
## The computer player's turn being played, for its line in AI_TURNS_LOG: {day, player, by,
## seconds, orders, replans, plans}. Empty between turns.
var _ai_turn := {}
## The replay being watched (REQUIREMENTS.md §16.7): {path, name, length, turns, seats}, where
## `seats` labels each player (RL checkpoints and Claude seats from the files beside the save).
var replay := {}


func _ready() -> void:
	Controls.install()
	add_child(preload("res://frontend/menu_repeat.gd").new())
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
	if OS.has_feature("web") and not rl_models.is_empty():
		var onnx_file := String(rl_models[0].get("onnx", ""))
		if onnx_file != "":
			_web_rl_init(onnx_file)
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
	seat_control = []
	_clear_online()
	online_seats = online.duplicate()
	player_names = names.map(clean_name)
	lesson = {}
	morning = {}
	game_dir = _new_game_dir(id)
	autosaving = true
	_mark_turn()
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


## Starts the RL host for `rl_seats`:
## - Web: WebGPU (`onnxruntime-web`) via `window.AokRlWeb` + `engine.rl_host_web`.
## - Desktop (`.v5bin`): pure-Rust embedded `PolicyV5` loaded straight from the `.pck` (zero Python).
## - Desktop (`.pt`, dev fallback): legacy local `.venv` Python sidecar (`engine.rl_host`).
## Returns "" or the error.
func _host_rl() -> String:
	rl_runtime = {}
	if rl_seats.is_empty():
		return ""
	var specs := []
	var embedded_file := ""
	var web_onnx_file := ""
	var use_python := false
	for s in rl_seats:
		var m: Dictionary = rl_models[int(s.model)]
		var file_name := String(m.file)
		var spec := {
			"player": int(s.player),
			"max_rounds": int(s.get("max_rounds", m.max_rounds)),
			"option_globals": bool(m.get("option_globals", false)),
		}
		if OS.has_feature("web"):
			var onnx_name := String(m.get("onnx", ""))
			if onnx_name == "":
				return "RL model %s has no web ONNX export" % file_name
			web_onnx_file = onnx_name
			spec["model"] = onnx_name
		elif file_name.ends_with(".v5bin"):
			embedded_file = file_name
			spec["model"] = file_name
		else:
			use_python = true
			spec["model"] = ProjectSettings.globalize_path("res://Assets/rl_models/" + file_name)
		if m.has("search_k"):
			spec["search_k"] = int(m.search_k)
		if use_python and m.has("critic"):
			spec["critic"] = ProjectSettings.globalize_path("res://Assets/rl_models/" + String(m.critic))
		if m.has("root_explore"):
			spec["root_explore"] = int(m.root_explore)
		if m.has("lookahead_rounds"):
			spec["lookahead_rounds"] = int(m.lookahead_rounds)
		if m.has("lookahead_rounds_fog"):
			spec["lookahead_rounds_fog"] = int(m.lookahead_rounds_fog)
		if m.has("max_replans_per_turn"):
			spec["max_replans_per_turn"] = int(m.max_replans_per_turn)
		specs.append(spec)

	if OS.has_feature("web"):
		_web_rl_init(web_onnx_file)
		var st := _web_rl_status()
		if st.get("error") != null:
			return "Cannot start WebGPU RL: %s" % String(st.error)
		if st.get("ready", false):
			var rec_k := int(st.get("recommended_k", 24))
			for sp in specs:
				if sp.has("search_k") and int(sp.search_k) > rec_k:
					sp["search_k"] = rec_k
		var rw: Dictionary = JSON.parse_string(engine.rl_host_web(JSON.stringify(specs)))
		if not rw.ok:
			return "Cannot start Web RL seats: %s" % rw.error
		var active_k := int(specs[0].get("search_k", 1))
		_update_web_rl_runtime(active_k, st)
		return ""

	if not use_python and embedded_file != "":
		var path := "res://Assets/rl_models/" + embedded_file
		if not FileAccess.file_exists(path):
			return "Bundled RL model not found: %s" % path
		var bytes := FileAccess.get_file_as_bytes(path)
		var re: Dictionary = JSON.parse_string(engine.rl_host_embedded(bytes, JSON.stringify(specs)))
		if not re.ok:
			return "Cannot start embedded RL seats: %s" % re.error
		var is_gpu := bool(re.get("is_gpu", false))
		var backend := String(re.get("backend", "GPU" if is_gpu else "CPU"))
		rl_runtime = {
			"k": int(specs[0].get("search_k", 1)),
			"is_gpu": is_gpu,
			"accel": "GPU" if is_gpu else "CPU",
			"detail": backend,
		}
		return ""

	var root := ProjectSettings.globalize_path("res://")
	var r: Dictionary = JSON.parse_string(engine.rl_host(root.path_join(".venv/bin/python"),
		root.path_join("aok-rl/python"), JSON.stringify(specs)))
	if not r.ok:
		return "Cannot start the RL seats: %s" % r.error
	rl_runtime = {
		"k": int(specs[0].get("search_k", 1)),
		"is_gpu": false,
		"accel": "Python",
		"detail": "Local Python sidecar",
	}
	return ""


func _update_web_rl_runtime(k: int, st: Dictionary) -> void:
	if not st.get("ready", false):
		rl_runtime = {
			"k": k,
			"is_gpu": false,
			"accel": "Loading...",
			"detail": "Initializing WebGPU / WASM inference...",
		}
		return
	var provider := String(st.get("provider", "wasm"))
	var is_gpu := provider == "webgpu"
	rl_runtime = {
		"k": k,
		"is_gpu": is_gpu,
		"accel": "GPU" if is_gpu else "CPU",
		"detail": "WebGPU (onnxruntime-web)" if is_gpu else "WASM CPU fallback (enable WebGPU in your browser for K=24 GPU)",
	}


## Short HUD badge describing the active RL seat's search width K and acceleration backend.
func rl_badge() -> Dictionary:
	if rl_seats.is_empty() or rl_runtime.is_empty():
		return {}
	var k := int(rl_runtime.get("k", 1))
	var accel := String(rl_runtime.get("accel", "CPU"))
	var detail := String(rl_runtime.get("detail", accel))
	return {
		"text": "RL K=%d · %s" % [k, accel],
		"progress_text": "Looking ahead · K=%d · %s" % [k, accel],
		"tooltip": "RL bot lookahead K=%d\nBackend: %s" % [k, detail],
		"is_gpu": bool(rl_runtime.get("is_gpu", false)),
	}


func _web_rl_init(onnx_file: String) -> void:
	if not OS.has_feature("web"):
		return
	var bridge = JavaScriptBridge.get_interface("AokRlWeb")
	if bridge != null:
		bridge.init("./" + onnx_file)


func _web_rl_status() -> Dictionary:
	if not OS.has_feature("web"):
		return {}
	var bridge = JavaScriptBridge.get_interface("AokRlWeb")
	if bridge == null:
		return {"ready": false, "error": "AokRlWeb bridge script not loaded"}
	var s := String(bridge.statusJson())
	var parsed = JSON.parse_string(s)
	return parsed if parsed is Dictionary else {}


## Pumps one asynchronous WebGPU inference step between `aok-gdext` and `window.AokRlWeb`.
func _pump_web_rl() -> void:
	if not OS.has_feature("web") or rl_seats.is_empty():
		return
	var bridge = JavaScriptBridge.get_interface("AokRlWeb")
	if bridge == null:
		return
	var done_s := String(bridge.takeCompletedJson())
	if done_s != "":
		var payload = JSON.parse_string(done_s)
		if payload is Dictionary:
			var logits := Marshalls.base64_to_raw(String(payload.logitsB64)).to_float32_array()
			var values := Marshalls.base64_to_raw(String(payload.valuesB64)).to_float32_array()
			engine.rl_submit_eval_result(int(payload.batchId), logits, values)
	var st := _web_rl_status()
	if not rl_runtime.is_empty() and st.get("ready", false) and rl_runtime.get("accel", "") == "Loading...":
		_update_web_rl_runtime(int(rl_runtime.get("k", 1)), st)
	if not st.get("ready", false) or st.get("busy", false):
		return
	var batch_bytes: PackedByteArray = engine.rl_poll_eval_batch()
	if not batch_bytes.is_empty():
		bridge.evalPackedBatchB64(Marshalls.raw_to_base64(batch_bytes))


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
	rl_runtime = {}
	seat_control = []
	_clear_online()
	player_names = []
	game_dir = ""
	autosaving = false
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
	# Finishing the campaign turns the tips off by default (TUTORIAL.md §6).
	if id == "joan6" and not tutorial().has("tips_chosen"):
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
	if OS.has_feature("web") and not rl_seats.is_empty():
		_pump_web_rl()
	var player := engine.active_player()
	var day := engine.round_number()
	var r: Dictionary = JSON.parse_string(engine.ai_step())
	if OS.has_feature("web") and not rl_seats.is_empty():
		_pump_web_rl()
	_time_ai_step(day, player, r)
	return r


## Adds a step of the computer player's turn to `_ai_turn`, and logs the turn once it is over.
func _time_ai_step(day: int, player: int, r: Dictionary) -> void:
	if _ai_turn.is_empty():
		var by := "AI"
		for s in rl_seats:
			if int(s.player) == player:
				by = String(rl_models[int(s.model)].file)
		_ai_turn = {"day": day, "player": player + 1, "by": by, "seconds": 0.0, "orders": 0,
			"replans": 0, "plans": []}
	_ai_turn.seconds += float(r.get("compute_seconds", 0.0))
	var plan = r.get("plan")
	if plan is Dictionary:
		plan.after_orders = _ai_turn.orders
		# JSON's numbers come back as floats: keep the tiles whole.
		for k in ["new_units", "new_buildings"]:
			if plan.has(k):
				plan[k] = plan[k].map(func(p): return [int(p[0]), int(p[1])])
		_ai_turn.plans.append(plan)
		if plan.reason != "turn start":
			_ai_turn.replans += 1
	if r.get("command") != null and r.ok:
		_ai_turn.orders += 1
	if r.get("failure") != null:
		_ai_turn.failure = r.failure
	if r.get("ended", false) or not engine.is_ai_turn():
		_log_ai_turn()


## Appends `_ai_turn` to the game folder's AI_TURNS_LOG, one JSON object a line.
func _log_ai_turn() -> void:
	var turn := _ai_turn
	_ai_turn = {}
	if not _keeps_saves():
		return
	turn.seconds = snappedf(turn.seconds, 0.001)
	_append_lines(game_dir + "/" + AI_TURNS_LOG, [JSON.stringify(turn, "", false)])


func _append_lines(path: String, lines: Array) -> void:
	var f := FileAccess.open(path,
		FileAccess.READ_WRITE if FileAccess.file_exists(path) else FileAccess.WRITE)
	if f == null:
		push_warning("cannot write %s: %s" % [path, error_string(FileAccess.get_open_error())])
		return
	f.seek_end()
	for line in lines:
		f.store_line(line)


## How an AI seat's turn plays out on screen: [name, seconds to hold after each command the
## viewer can see]. Instant plays one command a frame without animation; Step (-1) waits for
## the player to ask for the next one.
const AI_SPEEDS := [["Instant", 0.0], ["Fast", 0.15], ["Normal", 0.5], ["Slow", 1.2], ["Step", -1.0]]
const AI_SPEED_DEFAULT := 1


## The chosen AI playback speed: an index into AI_SPEEDS, kept in the profile.
func ai_speed() -> int:
	return clampi(int(profile.get("ai_speed", AI_SPEED_DEFAULT)), 0, AI_SPEEDS.size() - 1)


func set_ai_speed(i: int) -> void:
	profile.ai_speed = clampi(i, 0, AI_SPEEDS.size() - 1)
	save_profile()


## An option list of the AI playback speeds, showing and setting the chosen one.
func ai_speed_option() -> OptionButton:
	var o := OptionButton.new()
	for sp in AI_SPEEDS:
		o.add_item(sp[0])
	o.select(ai_speed())
	o.tooltip_text = "How fast computer players' moves are shown, not how long they think. Step: one move or attack at a time; press Next (Space) for the next."
	o.item_selected.connect(set_ai_speed)
	return o


func view(viewer: int) -> Dictionary:
	return JSON.parse_string(engine.get_view(viewer))


func terrain() -> Dictionary:
	return JSON.parse_string(engine.get_terrain())


## A unit as `viewer` may know it, and what it can do when it is theirs on their turn; empty
## for another team's unit out of their sight.
func unit_actions(id: int, viewer: int) -> Dictionary:
	var r = JSON.parse_string(engine.get_unit_actions(id, viewer))
	return r if r is Dictionary else {}


## A building as `viewer` may know it, as `unit_actions`.
func building_actions(id: int, viewer: int) -> Dictionary:
	var r = JSON.parse_string(engine.get_building_actions(id, viewer))
	return r if r is Dictionary else {}


func player_actions() -> Dictionary:
	return JSON.parse_string(engine.get_player_actions())


## Fills `popup` with the saved games, each a submenu of its saves; choosing one asks who plays
## each seat (LoadSeatsDialog), then loads it, and `on_error` gets the error if that fails.
## Returns false when there are no saves.
func fill_load_menu(popup: PopupMenu, on_error: Callable) -> bool:
	for c in popup.get_children():
		if c is PopupMenu:
			popup.remove_child(c)
			c.queue_free()
	popup.clear()
	var games := list_games()
	for g in games:
		var sub := PopupMenu.new()
		sub.max_size = Vector2i(16384, 600)
		for i in g.saves.size():
			sub.add_item(str(g.saves[i].label), i)
		sub.id_pressed.connect(func(i): choose_seats_and_load(g, g.saves[i], on_error))
		popup.add_submenu_node_item(str(g.title), sub)
	popup.max_size = Vector2i(16384, 600)
	return not games.is_empty()


## Asks who plays each seat of `save` (of `game`, entries of `list_games`), as it was saved to
## begin with, then loads it with those seats. `on_error` gets the error if that fails.
func choose_seats_and_load(game: Dictionary, save: Dictionary, on_error: Callable) -> void:
	var seats := saved_seats(save.path)
	if seats.has("error"):
		on_error.call(seats.error)
		return
	var dialog := LoadSeatsDialog.make(game, save, seats, func(chosen: Dictionary):
		var err := load_save(game, save, chosen)
		if err != "":
			on_error.call(err))
	get_tree().current_scene.add_child(dialog)
	dialog.popup_centered()


## The seats of the save at `path` as it was saved: {players: [PlayerConfig], claude, online,
## rl: [{player, model, max_rounds}], control, names}, or {error}.
func saved_seats(path: String) -> Dictionary:
	var bytes := FileAccess.get_file_as_bytes(path)
	if bytes.is_empty():
		return {"error": "cannot read %s" % path}
	var r: Dictionary = JSON.parse_string(engine.save_seats(bytes))
	if not r.ok:
		return {"error": str(r.error)}
	var base := path.trim_suffix(".aok")
	return {"players": r.players, "claude": _claude_seats_of(base),
		"online": _seats_beside(base, ".online.json"), "rl": _rl_seats_of(base).seats,
		"control": _control_of(base), "names": names_beside(base)}


## Saves the match in its folder as the player's own save. Returns "" or the error.
func save_game() -> String:
	if game_dir == "":
		game_dir = _new_game_dir(map_id)
	return _write_save(game_dir, "saved_day%03d_%s" % [engine.round_number(),
		Time.get_datetime_string_from_system().replace(":", "-")])


## Called each time a turn passes, and at the end of the match: rewrites LATEST with the whole
## log, and keeps a save of the turn that just ended. Dev runs (--autoplay) keep none unless
## --autosave is given.
func autosave() -> void:
	if not _keeps_saves():
		return
	var err := _write_save(game_dir, LATEST)
	var ended := engine.round_number() != _turn_round or engine.active_player() != _turn_player
	if err == "" and ended and _turn_player >= 0:
		err = _write_save(game_dir, "day_%03d_p%d" % [_turn_round, _turn_player + 1])
	_mark_turn()
	if err != "":
		push_warning("autosave failed: " + err)


## Whether this match autosaves: see `autosave`.
func _keeps_saves() -> bool:
	var args := OS.get_cmdline_user_args()
	return autosaving and game_dir != "" and (not "--autoplay" in args or "--autosave" in args)


func _mark_turn() -> void:
	_ai_turn = {}
	_turn_round = engine.round_number()
	_turn_player = engine.active_player()


## A new, empty game folder for a match on `map`, with its game.json. `from`: the game it
## carries on from, if any.
func _new_game_dir(map: String, from := "") -> String:
	var stamp := Time.get_datetime_string_from_system().replace(":", "-")
	var dir := "%s/%s_%s" % [SAVES_DIR, map if map != "" else "game", stamp]
	var unique := dir
	var i := 2
	while DirAccess.dir_exists_absolute(unique):
		unique = "%s_%d" % [dir, i]
		i += 1
	DirAccess.make_dir_recursive_absolute(unique)
	var f := FileAccess.open(unique + "/game.json", FileAccess.WRITE)
	if f != null:
		var meta := {"map": map, "started": Time.get_datetime_string_from_system(false, true)}
		if from != "":
			meta["from"] = _without_from(from)
		f.store_string(JSON.stringify(meta, "\t"))
	return unique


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
	_write_seats("%s/%s.control.json" % [dir, slot], seat_control)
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


## `seats` (player indices or seat entries) in the file `path`, or no file when there are none.
func _write_seats(path: String, seats: Array) -> void:
	if seats.is_empty():
		if FileAccess.file_exists(path):
			DirAccess.remove_absolute(path)
		return
	var f := FileAccess.open(path, FileAccess.WRITE)
	if f != null:
		f.store_string(JSON.stringify(seats))


## Every game with saves, newest first: [{dir, title, map, time, saves: [{slot, path, label,
## time}]}]; each game's saves newest first, LATEST at the top.
func list_games() -> Array:
	var out := []
	for d in DirAccess.get_directories_at(SAVES_DIR):
		var dir: String = SAVES_DIR + "/" + d
		var saves := _saves_in(dir)
		if saves.is_empty():
			continue
		var meta := _game_meta(dir)
		var map: String = str(meta.get("map", ""))
		var title := "%s · %s" % [map.capitalize() if map != "" else "Game",
			str(meta.get("started", "")).left(16)]
		if meta.has("from"):
			title += " (from %s)" % _without_from(str(meta.from))
		out.append({"dir": dir, "title": title, "map": map, "saves": saves,
			"time": saves.map(func(x): return x.time).max()})
	out.sort_custom(func(a, b): return a.time > b.time)
	return out


## The saves in `dir`, LATEST first, then newest first.
func _saves_in(dir: String) -> Array:
	var out := []
	if not DirAccess.dir_exists_absolute(dir):
		return out
	for f in DirAccess.get_files_at(dir):
		if f.ends_with(".aok"):
			var path: String = dir + "/" + f
			var slot := f.get_basename()
			out.append({"slot": slot, "path": path, "label": _save_label(slot, path),
				"time": FileAccess.get_modified_time(path)})
	out.sort_custom(func(a, b):
		if (a.slot == LATEST) != (b.slot == LATEST):
			return a.slot == LATEST
		return a.slot > b.slot if a.time == b.time else a.time > b.time)
	return out


## "Latest", "Day 7 · end of Rahul's turn", "Saved on day 7 at 14:03", or the file name.
func _save_label(slot: String, path: String) -> String:
	if slot == LATEST:
		return "Latest"
	var m := RegEx.create_from_string("^day_(\\d+)_p(\\d+)$").search(slot)
	if m != null:
		var names := names_beside(path.trim_suffix(".aok"))
		return "Day %d · end of %s's turn" % [m.get_string(1).to_int(),
			display_name(m.get_string(2).to_int() - 1, names)]
	m = RegEx.create_from_string("^saved_day(\\d+)_\\d{4}-\\d\\d-\\d\\dT(\\d\\d)-(\\d\\d)").search(slot)
	if m != null:
		return "Saved on day %d at %s:%s" % [m.get_string(1).to_int(), m.get_string(2), m.get_string(3)]
	return slot


## A game's title without what it carried on from: a game loaded from an earlier point of a
## game that was itself carried on names only that game, not the whole chain.
static func _without_from(title: String) -> String:
	return title.get_slice(" (from ", 0)


func _game_meta(dir: String) -> Dictionary:
	var path := dir + "/game.json"
	if not FileAccess.file_exists(path):
		return {}
	var m = JSON.parse_string(FileAccess.get_file_as_string(path))
	return m if m is Dictionary else {}


## Loads `save` of `game` (entries of `list_games`) as the live match. LATEST carries on in the
## game's folder; an earlier point starts a new folder, with the turn saves up to that point,
## so the game's later saves are kept. `seats` ({claude, online, rl, control}, as
## `choose_seats_and_load` chose them) says who plays each seat; empty, as saved. Returns "" or
## the error.
func load_save(game: Dictionary, save: Dictionary, seats := {}) -> String:
	var bytes := FileAccess.get_file_as_bytes(save.path)
	if bytes.is_empty():
		return "cannot read %s" % save.path
	var base: String = save.path.trim_suffix(".aok")
	var map: String = game.map
	var dir: String = game.dir
	if save.slot != LATEST:
		dir = _new_game_dir(map, game.title)
		var turns := []
		for x in game.saves:
			# Turn saves sort by name; within one second the times cannot tell them apart.
			var before: bool = x.slot <= save.slot if save.slot.begins_with("day_") \
				else x.time <= save.time
			if x.slot.begins_with("day_") and before:
				_copy_save(x.path.trim_suffix(".aok"), dir)
				turns.append(x.slot)
		_copy_ai_turns(game.dir, dir, turns)
	return _load_bytes(bytes, base, map, dir, seats)


## Copies the AI_TURNS_LOG lines of the turns `slots` ("day_007_p2") from game folder `from`.
func _copy_ai_turns(from: String, dir: String, slots: Array) -> void:
	var path := from + "/" + AI_TURNS_LOG
	if not FileAccess.file_exists(path):
		return
	var lines := []
	for line in FileAccess.get_file_as_string(path).split("\n", false):
		var t = JSON.parse_string(line)
		if t is Dictionary and "day_%03d_p%d" % [int(t.day), int(t.player)] in slots:
			lines.append(line)
	if not lines.is_empty():
		_append_lines(dir + "/" + AI_TURNS_LOG, lines)


## Copies the save at `base` and its seat files into `dir`.
func _copy_save(base: String, dir: String) -> void:
	var from := base.get_base_dir()
	var name := base.get_file()
	for f in DirAccess.get_files_at(from):
		if f.get_basename() == name or f.begins_with(name + "."):
			DirAccess.copy_absolute(from + "/" + f, dir + "/" + f)


## The map of the save at `path`, from its game's game.json ("" if it has none).
func _map_for_file(path: String) -> String:
	return str(_game_meta(path.get_base_dir()).get("map", ""))


## The Claude seats (player indices) kept beside the save at `base` (its path without .aok).
func _claude_seats_of(base: String) -> Array:
	return _seats_beside(base, ".claude.json")


## The seats played otherwise than the match began (`seat_control`), kept beside the save at
## `base`.
func _control_of(base: String) -> Array:
	var path := base + ".control.json"
	var out := []
	if FileAccess.file_exists(path):
		var c = JSON.parse_string(FileAccess.get_file_as_string(path))
		if c is Array:
			for e in c:
				if e is Dictionary and e.has("player"):
					out.append({"player": int(e.player), "personality": e.get("personality"),
						"difficulty": e.get("difficulty")})
	return out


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


## Loads a save's log as the live match, with the seats kept beside `base` (or `seats`, when
## given: {claude, online, rl, control}), and opens it. `dir`: the game folder it carries on in.
func _load_bytes(bytes: PackedByteArray, base: String, map: String, dir: String,
		seats := {}) -> String:
	var r: Dictionary = JSON.parse_string(engine.load_match(bytes))
	if not r.ok:
		return r.error
	lesson = {}
	morning = {}
	map_id = map
	game_dir = dir
	autosaving = true
	_mark_turn()
	claude_seats = seats.get("claude", _claude_seats_of(base))
	rl_seats = seats.get("rl", _rl_seats_of(base).seats)
	seat_control = seats.get("control", _control_of(base))
	_clear_online()
	online_seats = seats.get("online", _seats_beside(base, ".online.json"))
	player_names = names_beside(base)
	for c in seat_control:
		var ai = c.get("personality")
		var s: Dictionary = JSON.parse_string(engine.set_seat_ai(int(c.player),
			"" if ai == null else str(ai), str(c.get("difficulty", "Medium"))))
		if not s.ok:
			return str(s.error)
	var err := _host_claude()
	if err == "":
		err = _host_rl()
	if err == "":
		err = _host_online()
	if err != "":
		return err
	get_tree().change_scene_to_file(GAME_SCENE)
	return ""


## What Watch Replay offers, newest first: [{name, path}]. A game's LATEST holds its whole log,
## so each game is one entry.
func list_replays() -> Array:
	var out := []
	for g in list_games():
		out.append({"name": g.title, "path": g.saves[0].path})
	return out


## Opens the save file at `path` (`.aok`, any folder) in the replay viewer.
func open_replay(path: String, title := "") -> String:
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
	for c in _control_of(base):
		if not seats.has(c.player):
			seats[c.player] = "Human" if c.personality == null else "AI"
	replay = {"path": path, "base": base,
		"name": title if title != "" else path.get_file().get_basename(),
		"map": _map_for_file(path),
		"length": int(r.length), "turns": r.turns, "seats": seats, "names": names_beside(base),
		"saved": int(r.saved), "stopped": r.stopped}
	get_tree().change_scene_to_file(REPLAY_SCENE)
	return ""


## Leaves the replay for a live match from the point it shows, with the save's seats.
func branch_replay() -> String:
	var bytes := engine.replay_branch()
	var base: String = replay.base
	var map: String = replay.map
	var from: String = replay.name
	close_replay()
	return _load_bytes(bytes, base, map, _new_game_dir(map, from))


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
	rl_runtime = {}
	seat_control = []
	_clear_online()
	player_names = []
	lesson = {}
	morning = {}
	game_dir = ""
	autosaving = false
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
	rl_runtime = {}
	seat_control = []
	_clear_online()
	net_player = int(r.player)
	player_names = []
	lesson = {}
	morning = {}
	# The host keeps the match's save.
	game_dir = ""
	autosaving = false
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
