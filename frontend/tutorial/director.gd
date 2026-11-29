extends Node
## Runs the tutorial's advisor (Design Docs/TUTORIAL.md §4, §7.3): a lesson's script of steps,
## or, in an ordinary game, the advisor tips (§6). It listens to the game's `ui_event`s and the
## view, shows one short line at a time in the advisor box, marks tiles and controls, and sets
## the current task above the objectives. It never blocks or changes what the player may do.
##
## A script is JSON: {"steps": [step...], "reactive": [step...]}. A step:
##   "id"      unique name
##   "line"    the advisor's line; **bold** for controls
##   "more"    optional detail lines, behind More
##   "when"    trigger that starts it (main steps: after the previous one by default)
##   "until"   trigger that completes it; without one it completes when its line is read
##   "nudge"   said once if `until` is slow to come
##   "marks"   [{"tiles": [[x, y], ...]}, {"control": "end_turn"}, {"button": "Mill"}]
##   "basic"   a genre convention, dropped in brief mode
## Main steps run in order; reactive steps fire once, whenever their trigger is seen.
##
## Triggers: {"event": SIGNATURE} (it has happened: "camera_moved", "camera_zoomed",
## "selected:KIND", "moved:KIND", "moved:any", "cmd:TYPE", "cmd:TYPE:KIND", "refused:TYPE",
## "preview", "preview_ranged", "preview_terrain:TERRAIN", "end_turn", "engine:EVENT",
## "message:KIND"), {"round": N}, {"objective": I}, {"in_sight": WHAT}, {"on_tiles": [[x, y]]},
## {"own_damaged": "building" | "unit"}, {"cap": true}, {"pending": true}, {"age": AGE},
## {"techs": N}, {"offered": WHAT}, {"selected_error": TEXT}, {"build_option": KIND},
## {"unfinished_alone": true}, {"spawned": I}, {"all_done": true}, {"lost": true},
## {"own_building": KIND}, {"age_up_ready": true}, {"hero_lost": true}, {"victory": "Wonder"},
## {"ribbon": true},
## {"all": [...]}, {"any": [...]}, {"not": T}; {} always holds.

const Advisor := preload("res://frontend/tutorial/advisor.gd")
const Coach := preload("res://frontend/tutorial/coach.gd")
const TIPS_PATH := "res://frontend/tutorial/tips.json"
## Commands after which a slow step repeats its hint.
const NUDGE_AFTER := 5

var game: Node
var lesson := false
var steps: Array = []
var reactive: Array = []
var index := 0
var step_active := false
var fired := {}
var history := {}
var queue: Array = []
## Every line shown, for the Help list.
var seen_lines: Array = []
var silent := false
var brief := false
var commands_in_step := 0
var nudged := false
var box: PanelContainer
var coach: Node2D
var _last_actions := {}
var _box_hidden := false
## The current main step's marks, and each shown reactive line's, by its id.
var _step_marks: Array = []
var _line_marks := {}


func _ready() -> void:
	lesson = not Session.lesson.is_empty()
	var script := {}
	if lesson:
		script = Session.lesson_script(Session.lesson.id)
		silent = not Session.lesson.get("advisor", true)
		brief = Session.tutorial().brief
	else:
		var t = JSON.parse_string(FileAccess.get_file_as_string(TIPS_PATH))
		script = {"reactive": t.tips} if t is Dictionary else {}
		for id in Session.tutorial().tips_seen:
			fired[id] = true
	steps = script.get("steps", [])
	reactive = script.get("reactive", [])
	# A lesson may also run the ordinary game's tips ("tips": true).
	if script.get("tips", false):
		var t = JSON.parse_string(FileAccess.get_file_as_string(TIPS_PATH))
		if t is Dictionary:
			reactive = reactive + t.tips
	box = Advisor.new()
	box.next_pressed.connect(next_line)
	box.skip_pressed.connect(_skip_pressed)
	box.hidden_pressed.connect(func():
		_box_hidden = true
		box.visible = false)
	game.hud.add_child(box)
	coach = Coach.new()
	coach.hud = game.hud
	game.board.add_child(coach)
	game.ui_event.connect(_on_ui_event)
	if lesson and Session.morning.get("restore", false):
		_restore(Session.morning.director)
		Session.morning.erase("restore")
	_evaluate()
	if lesson:
		_snapshot_morning()


# --- Events --------------------------------------------------------------------------------

func _on_ui_event(kind: String, data: Dictionary) -> void:
	match kind:
		"camera":
			_record("camera_zoomed" if data.zoomed else "camera_moved")
		"selected":
			_last_actions = data.actions
			if data.has("unit"):
				_record("selected:" + str(data.unit.kind))
				if int(data.unit.owner) == game.viewer:
					_record("selected:own")
			else:
				_record("selected:" + str(data.building.kind))
		"moved":
			_record("moved:any")
			_record("moved:" + str(data.kind))
			_count_command()
		"submitted":
			_record("cmd:" + data.command)
			if data.kind != "":
				_record("cmd:%s:%s" % [data.command, data.kind])
			_count_command()
		"refused":
			_record("refused:" + data.command)
		"preview":
			_record("preview")
			_record("preview_terrain:" + str(data.terrain))
			if data.ranged:
				_record("preview_ranged")
		"end_turn":
			_record("end_turn")
			_count_command()
		"events":
			for e in data.events:
				if not e is Dictionary or e.is_empty():
					continue
				var key: String = e.keys()[0]
				if key == "Message":
					if int(e.Message.player) == game.viewer and e.Message.kind is Dictionary:
						_record("message:" + str(e.Message.kind.keys()[0]))
					elif int(e.Message.player) == game.viewer:
						_record("message:" + str(e.Message.kind))
				else:
					_record("engine:" + key)
		"turn_started":
			if lesson:
				_snapshot_morning()
	# The camera reports every frame of a pan; only its first report can change anything.
	if kind == "camera":
		var first := not history.has("camera_seen_" + str(data.zoomed))
		history["camera_seen_" + str(data.zoomed)] = true
		if not first:
			return
	_evaluate()


func _record(signature: String) -> void:
	history[signature] = true


func _count_command() -> void:
	commands_in_step += 1


# --- Steps ---------------------------------------------------------------------------------

func _evaluate() -> void:
	if game.view.is_empty() or not _my_turn():
		return
	if game.view.units.any(func(u): return int(u.owner) == game.viewer and u.is_hero):
		_record("had_hero")
	while index < steps.size():
		var s: Dictionary = steps[index]
		if brief and s.get("basic", false):
			index += 1
			continue
		if not step_active:
			if not holds(s.get("when", {})):
				break
			if s.has("until") and holds(s.until):
				index += 1
				continue
			_activate(s)
			if not s.has("until") and silent:
				_complete(s)
				continue
			break
		if s.has("until") and holds(s.until):
			_complete(s)
			continue
		if s.has("until") and not nudged and commands_in_step >= NUDGE_AFTER and s.has("nudge"):
			nudged = true
			_push(s.nudge, [], s.id + ":nudge")
		break
	for r in reactive:
		var id: String = r.id
		if fired.has(id) or not holds(r.get("when", {})):
			continue
		fired[id] = true
		if not lesson:
			Session.tutorial().tips_seen.append(id)
			Session.save_profile()
		_push(r.line, r.get("more", []), id)
		if r.has("marks") and not silent:
			_line_marks[id] = r.marks
			_apply_marks(false)
	_show_head()


func _activate(s: Dictionary) -> void:
	step_active = true
	commands_in_step = 0
	nudged = false
	if s.has("line"):
		_push(s.line, s.get("more", []), s.id)
		if s.has("until"):
			game.hud.set_task(_plain(s.line))
	_step_marks = s.get("marks", [])
	_apply_marks(true)


func _complete(s: Dictionary) -> void:
	# Doing the task skips what is left of its lines.
	queue = queue.filter(func(m): return m.id != s.id and m.id != s.id + ":nudge")
	step_active = false
	index += 1
	_step_marks = []
	_apply_marks(false)
	game.hud.set_task("")


## Marks the current step's tiles and controls, and those of reactive lines still showing.
## `focus` pans to the step's first tile.
func _apply_marks(focus: bool) -> void:
	var tiles: Array = []
	var targets: Array = []
	var all: Array = _step_marks.duplicate()
	for id in _line_marks:
		all.append_array(_line_marks[id])
	for m in all:
		if m.has("tiles"):
			tiles.append_array(m.tiles)
		if m.has("control") and game.hud.controls.has(m.control):
			targets.append(game.hud.controls[m.control])
		if m.has("button"):
			targets.append(str(m.button))
	coach.set_marks(tiles, targets)
	if focus:
		for m in _step_marks:
			if m.has("tiles") and not m.tiles.is_empty():
				game.camera.focus(Vector2(m.tiles[0][0], m.tiles[0][1]) * Art.TILE)
				break


# --- The box -------------------------------------------------------------------------------

func _push(line: String, more: Array, id: String) -> void:
	seen_lines.append({"line": line, "more": more})
	if silent:
		return
	queue.append({"line": line, "more": more, "id": id})
	_box_hidden = false


func _show_head() -> void:
	if queue.is_empty() or silent or _box_hidden:
		box.visible = false
		return
	var m: Dictionary = queue[0]
	box.show_line(m.line, m.more, queue.size() - 1)


## Next: drops the line shown; a main step without a task completes when its line is read, and
## in brief mode any step does.
func next_line() -> void:
	if queue.is_empty():
		return
	var m: Dictionary = queue.pop_front()
	if _line_marks.erase(m.id):
		_apply_marks(false)
	if step_active and index < steps.size() and m.id == steps[index].id:
		var s: Dictionary = steps[index]
		if not s.has("until") or brief:
			_complete(s)
	_evaluate()


func _skip_pressed() -> void:
	if lesson:
		set_silent(true)
	else:
		Session.tutorial().tips_enabled = false
		Session.tutorial().tips_chosen = true
		Session.save_profile()
		queue.clear()
		_line_marks.clear()
		_apply_marks(false)
		box.visible = false


func set_silent(on: bool) -> void:
	silent = on
	if on:
		queue.clear()
		_line_marks.clear()
		_apply_marks(false)
	_evaluate()


func _unhandled_input(event: InputEvent) -> void:
	if not box.visible or game.hud.overlay != null:
		return
	if event is InputEventKey and event.pressed and not event.echo:
		if event.keycode == KEY_SPACE and event.shift_pressed:
			_skip_pressed()
			get_viewport().set_input_as_handled()
		elif event.keycode in [KEY_SPACE, KEY_ENTER, KEY_KP_ENTER]:
			next_line()
			get_viewport().set_input_as_handled()
	elif event is InputEventJoypadButton and event.pressed and event.button_index == JOY_BUTTON_A:
		next_line()
		get_viewport().set_input_as_handled()


func _plain(s: String) -> String:
	return s.replace("**", "")


# --- Triggers ------------------------------------------------------------------------------

func _my_turn() -> bool:
	var v: Dictionary = game.view
	return (int(v.active_player) == game.viewer and not game.ai_running and not game.claude_running and not game.remote_running) \
		or v.outcome != null


func _me() -> Dictionary:
	return game.view.players[int(game.view.viewer)]


func _friendly(owner: int) -> bool:
	if owner == game.viewer:
		return true
	var mine := int(_me().team)
	return mine != 0 and int(game.view.players[owner].team) == mine


func holds(t: Dictionary) -> bool:
	var v: Dictionary = game.view
	for k in t:
		var val = t[k]
		var ok := true
		match k:
			"start":
				ok = true
			"event":
				ok = history.has(val)
			"round":
				ok = int(v.round) >= int(val)
			"objective":
				ok = v.mission != null and bool(v.mission.met[int(val)])
			"spawned":
				ok = v.mission != null and bool(v.mission.spawned[int(val)])
			"in_sight":
				ok = _in_sight(str(val))
			"on_tiles":
				ok = v.units.any(func(u):
					return int(u.owner) == game.viewer and val.any(func(p): return int(p[0]) == int(u.x) and int(p[1]) == int(u.y)))
			"own_damaged":
				if val == "building":
					ok = v.buildings.any(func(b): return int(b.owner) == game.viewer and b.complete and int(b.hp) < 100)
				else:
					ok = v.units.any(func(u): return int(u.owner) == game.viewer and not u.newly_trained and int(u.hp) < 100)
			"cap":
				ok = int(_me().unit_count) >= int(_me().unit_cap)
			"pending":
				ok = _me().pending != null
			"age":
				ok = ["Dark", "Feudal", "Castle", "Imperial"].find(_me().age) >= ["Dark", "Feudal", "Castle", "Imperial"].find(val)
			"techs":
				ok = int(_me().techs_this_age) >= int(val)
			"offered":
				ok = _offered(str(val))
			"selected_error":
				ok = _selected_error(str(val))
			"build_option":
				ok = _last_actions.get("builds", []).any(func(b): return b.kind == val and b.error == null)
			"unfinished_alone":
				ok = v.buildings.any(func(b):
					return int(b.owner) == game.viewer and not b.complete \
						and not v.units.any(func(u): return int(u.owner) == game.viewer and int(u.x) == int(b.x) and int(u.y) == int(b.y)))
			"all_done":
				ok = not v.units.any(func(u):
					return int(u.owner) == game.viewer and not u.has_moved and not u.has_acted and not u.newly_trained)
			"lost":
				ok = v.outcome != null and int(v.outcome.winner) != game.viewer
			"own_building":
				ok = v.buildings.any(func(b): return int(b.owner) == game.viewer and b.kind == val)
			"age_up_ready":
				ok = game.player_actions.get("age_up", {}).get("error", "") == null
			"hero_lost":
				ok = history.has("had_hero") and not v.units.any(func(u): return int(u.owner) == game.viewer and u.is_hero)
			"victory":
				ok = v.victory is Dictionary and v.victory.has(val)
			"ribbon":
				ok = v.units.any(func(u): return int(u.owner) == game.viewer and int(u.ribbons) > 0)
			"all":
				ok = val.all(func(x): return holds(x))
			"any":
				ok = val.any(func(x): return holds(x))
			"not":
				ok = not holds(val)
			_:
				push_warning("unknown tutorial trigger " + k)
				ok = false
		if not ok:
			return false
	return true


func _in_sight(what: String) -> bool:
	var v: Dictionary = game.view
	var vis: String = v.visibility
	var w := int(game.terrain.width)
	var visible := func(x, y): return vis[int(y) * w + int(x)] == "V"
	match what:
		"pickup":
			return not v.pickups.is_empty()
		"ruin":
			return not v.ruins.is_empty()
		"relic":
			return not v.relics.is_empty()
		"white_flag":
			return not v.white_flags.is_empty()
		"mill_flag":
			return not v.mill_flags.is_empty()
		"enemy":
			return v.units.any(func(u): return not _friendly(int(u.owner)) and visible.call(u.x, u.y))
		"enemy_building":
			return v.buildings.any(func(b): return not _friendly(int(b.owner)))
		"river":
			for y in int(game.terrain.height):
				for x in w:
					if visible.call(x, y) and game.terrain_layer.terrain_at(Vector2i(x, y)) == "RIVER":
						return true
			return false
	if what.begins_with("building:"):
		var kind := what.trim_prefix("building:")
		return v.buildings.any(func(b): return b.kind == kind and not _friendly(int(b.owner)))
	return v.units.any(func(u): return u.kind == what and visible.call(u.x, u.y))


## Whether the selected own unit or building offers `what`: "merges", "converts", "heals",
## "attacks", "powers", "builds", "train", "research", or a button label's start ("Repair").
func _offered(what: String) -> bool:
	var a := _last_actions
	if a.is_empty() or game.selection.is_empty():
		return false
	if a.has(what) and a[what] is Array:
		return a[what].any(func(x): return not x is Dictionary or x.get("error") == null)
	for o in a.get("others", []):
		if str(o.label).begins_with(what):
			return true
	return false


func _selected_error(text: String) -> bool:
	for group in ["train", "research", "builds", "others", "powers"]:
		for x in _last_actions.get(group, []):
			if x is Dictionary and x.get("error") != null and str(x.error).contains(text):
				return true
	return false


# --- Lesson end, Help, morning -------------------------------------------------------------

## Why the lesson was lost, in one line.
func failure_reason() -> String:
	var hero_alive: bool = game.view.units.any(func(u): return int(u.owner) == game.viewer and u.is_hero)
	if not hero_alive:
		return "Joan has fallen."
	return "The lesson can no longer be won."


## The game menu's advisor entries: Help, and in lessons dialogue and brief mode switches.
func add_menu_items(v: VBoxContainer) -> void:
	var help := Ui.button("Advisor: Help")
	help.tooltip_text = "Every advisor line so far"
	help.pressed.connect(_show_help)
	v.add_child(help)
	if not lesson:
		return
	var talk := Ui.button("Advisor: " + ("Resume dialogue" if silent else "Skip dialogue"))
	talk.pressed.connect(func():
		set_silent(not silent)
		game.hud.close_overlay())
	v.add_child(talk)
	var b := Ui.button("Advisor: Brief mode " + ("on" if brief else "off"))
	b.tooltip_text = "Only what this game does differently; skip genre basics"
	b.pressed.connect(func():
		brief = not brief
		Session.tutorial().brief = brief
		Session.save_profile()
		game.hud.close_overlay()
		_evaluate())
	v.add_child(b)


func _show_help() -> void:
	var v: VBoxContainer = game.hud._overlay(0.6)
	v.add_child(Ui.heading("Advisor"))
	var text := RichTextLabel.new()
	text.bbcode_enabled = true
	text.custom_minimum_size = Vector2(620, 420)
	var lines := PackedStringArray()
	for m in seen_lines:
		lines.append("• " + Advisor.bold(m.line))
		for x in m.more:
			lines.append("    [color=#d8cfb8]" + Advisor.bold(x) + "[/color]")
	text.text = "\n".join(lines) if not lines.is_empty() else "Nothing yet."
	v.add_child(text)
	var close := Ui.button("Close")
	close.pressed.connect(game.hud.close_overlay)
	v.add_child(close)


func _state() -> Dictionary:
	return {"index": index, "step_active": step_active, "fired": fired.duplicate(),
		"history": history.duplicate(), "seen_lines": seen_lines.duplicate(), "silent": silent}


func _restore(s: Dictionary) -> void:
	index = int(s.index)
	step_active = false
	fired = s.fired.duplicate()
	history = s.history.duplicate()
	seen_lines = s.seen_lines.duplicate()
	silent = s.silent


## The start of the player's day: kept for "Retry from this morning".
func _snapshot_morning() -> void:
	if game.view.outcome != null or int(game.view.active_player) != game.viewer:
		return
	Session.morning = {"save": Session.engine.save_match(), "director": _state()}
