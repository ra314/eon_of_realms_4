extends Node
## The match screen: renders the engine's view for the player whose turn it is, turns clicks into
## the commands the engine offers, and passes the turn between hotseat players. AI seats play
## their turns one command per frame, seen through the last human player's eyes, holding after
## each command that player can see for as long as the chosen AI speed says (or until Next); Claude seats
## play theirs through Claude Code, whose requests are served every frame. Online, seats played on
## other machines are waited for in the same way, and their commands arrive every frame.

const TerrainLayer := preload("res://frontend/game/terrain_layer.gd")
const Board := preload("res://frontend/game/board.gd")
const FogLayer := preload("res://frontend/game/fog_layer.gd")
const CameraRig := preload("res://frontend/game/camera.gd")
const Hud := preload("res://frontend/game/hud.gd")
const Director := preload("res://frontend/tutorial/director.gd")
const ScriptDialog := preload("res://frontend/tutorial/script_dialog.gd")
const T := Art.TILE

const MOVE_COLOR := Color("3f8cff")
const ATTACK_COLOR := Color("ff4a3a")
const HEAL_COLOR := Color("5fdc5a")
const CONVERT_COLOR := Color("ffd84a")
const MERGE_COLOR := Color("4ae0e0")
const BUILD_COLOR := Color("ff9a2a")
## Delay before the second strike of a battle, as in the original.
const COUNTER_DELAY := 0.35

## What the player did, for the tutorial's advisor (frontend/tutorial/director.gd): "camera",
## "selected", "moved", "submitted", "refused", "preview", "end_turn", "events", "refreshed".
signal ui_event(kind: String, data: Dictionary)

var terrain_layer: Node2D
var board: Node2D
var fog: Node2D
var camera: Camera2D
var hud: CanvasLayer
var sound := AudioStreamPlayer.new()

var terrain: Dictionary
var terrain_records := {}
var view: Dictionary = {}
var player_actions: Dictionary = {}
## Whose eyes the map is shown through: the active player once they begin their turn.
var viewer := 0
var busy := false
## True while an AI seat plays its turn.
var ai_running := false
## Seconds left to hold after the AI's last command the viewer saw (Session.AI_SPEEDS).
var _ai_wait := 0.0
## Step mode: the AI's last seen command waits for Next.
var _ai_hold := false
## Finish Turn: the rest of this AI turn plays at once.
var _ai_finishing := false
## True while a Claude seat plays its turn (ARCHITECTURE.md §14.13).
var claude_running := false
## True while a seat played on another machine has its turn (ARCHITECTURE.md §12).
var remote_running := false
## Online, as a client: the connection to the host is gone.
var _net_lost := false
## The match's end has been autosaved (a win mid-turn ends it before any turn passes).
var _end_saved := false
## A turn change's events with a capture among them, for the next hotseat player once they are ready.
var _handoff_events: Array = []

## The selection: {"unit": id} or {"building": id}, with the engine's actions for it.
var selection := {}
var actions := {}
## "x,y" → [kind, action] for the selected unit's (or chosen building's) tile options.
var targets := {}
var build_choice = null
## The tutorial's advisor, in lessons and when advisor tips are on; null otherwise.
var director: Node
## A mission script's dialogue (the tutorial campaign); null in other matches.
var script_dialog: Node


func _ready() -> void:
	for r in Session.catalog.terrain:
		terrain_records[r.kind] = r
	terrain = Session.terrain()
	var world := Node2D.new()
	add_child(world)
	# A map that wraps east–west is drawn repeated side by side, so the far edge shows past each
	# edge and the camera can pan round without end.
	var map_root: Node2D = world
	if terrain.get("wrap_x", false):
		var strip := Parallax2D.new()
		strip.repeat_size = Vector2(int(terrain.width) * T, 0)
		strip.repeat_times = 4
		world.add_child(strip)
		map_root = strip
	terrain_layer = TerrainLayer.new()
	map_root.add_child(terrain_layer)
	board = Board.new()
	map_root.add_child(board)
	fog = FogLayer.new()
	fog.wrap_x = terrain.get("wrap_x", false)
	map_root.add_child(fog)
	camera = CameraRig.new()
	camera.moved.connect(func(zoomed):
		_unit_round_stale = true
		ui_event.emit("camera", {"zoomed": zoomed}))
	# The mouse wheel scrolls an open overlay (Research, Library, …), not the map's zoom.
	camera.mouse_blocked = func(): return hud != null and hud.overlay != null
	world.add_child(camera)
	hud = Hud.new()
	hud.game = self
	add_child(hud)
	sound.stream = load("res://Assets/notification.wav")
	sound.bus = "Effects"
	add_child(sound)

	terrain_layer.build(terrain)
	camera.bounds = Rect2(Vector2.ZERO, Vector2(terrain.width, terrain.height) * T)
	if terrain.get("wrap_x", false):
		camera.wrap_width = int(terrain.width) * T
	camera.zoom = Vector2.ONE
	RenderingServer.set_default_clear_color(FogLayer.BLACKMAP)
	viewer = Session.engine.active_player()
	refresh()
	_start_director()
	var humans := _humans()
	if Session.engine.is_ai_turn() or Session.engine.is_claude_turn() \
			or Session.engine.is_remote_turn():
		if not humans.is_empty():
			viewer = humans[0]
		refresh()
		_focus_on_own()
		if Session.engine.is_ai_turn():
			_start_ai()
		elif Session.engine.is_claude_turn():
			_start_claude()
		else:
			_start_remote()
	elif humans.size() > 1:
		_focus_on_own()
		_show_handoff(viewer)
	else:
		begin_turn()
	# A map won by holding out (Hannibal's Crossing): say so as the match opens; the day counter
	# keeps showing it.
	if view.get("hold_out") != null and int(view.round) == 1:
		hud.show_toast(hud.hold_out_text(view))
	if Session.is_hosting():
		hud.show_toast("Hosting online. " + Session.join_hint())


## The advisor: a lesson's script, or the advisor tips in an ordinary game.
func _start_director() -> void:
	var mission = view.get("mission")
	if Session.lesson.is_empty() and mission != null:
		# A lesson loaded from a save.
		for l in Session.lessons():
			if l.id == mission.id:
				Session.lesson = l.duplicate()
				Session.lesson.advisor = true
	# The tutorial campaign talks through its own script; no advisor beside it.
	if mission != null and mission.get("script") != null:
		Session.morning.erase("restore")
		script_dialog = ScriptDialog.new()
		script_dialog.game = self
		add_child(script_dialog)
		if not script_dialog.refocus():
			_focus_on_own()
		return
	var tips: bool = Session.tutorial().tips_enabled and _humans().size() == 1
	if Session.lesson.is_empty() and not tips:
		return
	director = Director.new()
	director.game = self
	add_child(director)


## "Retry from this morning" after a lost lesson: the day's save, and the advisor as it was.
func retry_morning() -> void:
	var m: Dictionary = Session.morning
	var r: Dictionary = JSON.parse_string(Session.engine.load_match(m.save))
	if not r.ok:
		hud.show_toast(str(r.error), true)
		return
	m.restore = true
	get_tree().reload_current_scene()


# --- Engine round trips ----------------------------------------------------------------------

func refresh() -> void:
	view = Session.view(viewer)
	player_actions = Session.player_actions()
	board.update_view(view)
	fog.update_visibility(int(terrain.width), view.visibility)
	hud.update_top(view, player_actions)
	hud.update_log(view.messages)
	hud.update_objectives(view.get("mission"))
	if not selection.is_empty():
		_reselect()
	ui_event.emit("refreshed", {})
	if view.outcome == null:
		Audio.play_civ(String(view.players[viewer].civ))
	else:
		var humans := _humans()
		Audio.play_outcome(humans.is_empty() or humans.has(int(view.outcome.winner)))
		if not _end_saved:
			_end_saved = true
			Session.autosave()
		hud.show_results(view.outcome)


## Sends an action's `command` (from the engine) and redraws.
func submit_action(action: Dictionary) -> bool:
	if busy or ai_running or claude_running or remote_running or action.get("command") == null:
		return false
	var r := Session.submit(action.command)
	if not r.ok:
		hud.show_toast(str(r.error), true)
		ui_event.emit("refused", {"command": command_type(action.command), "error": str(r.error)})
		refresh()
		return false
	ui_event.emit("submitted", command_info(action.command))
	var cmd = action.command
	if cmd is Dictionary and (cmd.has("BuildBuilding") or cmd.has("RepairBuilding") or cmd.has("FinishBuilding")):
		# No voice: the original's villagers say nothing when told to build.
		var builder = board.unit_nodes.get(int(cmd.values()[0].builder_id))
		if builder and builder.moving:
			builder.arrived.connect(builder.play_once.bind(&"Build"), CONNECT_ONE_SHOT)
		elif builder:
			builder.play_once(&"Build")
	_after(r.events)
	# The order is given: the keyboard / controller goes back to the map, out of the side
	# panel's buttons.
	_unfocus()
	return true


## Sounds a capture among `events`, once however many buildings changed hands, if the viewer
## made it, lost by it or sees it. Call it while `view` is still from before the events. When
## the turn is passing to another hotseat player, it waits for them to press Begin Turn.
func _capture_sound(events: Array) -> void:
	var handing_off := _hands_off()
	for e in events:
		if not e is Dictionary or not e.has("Message"):
			continue
		var kind = e.Message.kind
		if not kind is Dictionary or not kind.has("BuildingCaptured"):
			continue
		if handing_off:
			_handoff_events = events
			return
		var c: Dictionary = kind.BuildingCaptured
		var b = _find_by_id(view.buildings, int(c.building_id))
		if int(c.new_owner) == viewer or (b != null \
				and (int(b.owner) == viewer or _seen_in(view, [b.x, b.y]))):
			Audio.play_capture()
			return


## Sounds the heals and conversions among `events` on units the viewer sees. Call it while
## `view` is still from before the events.
func _monk_sound(events: Array) -> void:
	for e in events:
		if not e is Dictionary or not e.get("Audio") is Dictionary:
			continue
		var a: Dictionary = e.Audio
		if a.has("MonkHeal") and _view_unit(int(a.MonkHeal.target_id)) != null:
			Audio.play_heal()
		elif a.has("MonkConvert") and _view_unit(int(a.MonkConvert.target_id)) != null:
			Audio.play_convert(a.MonkConvert.success)


## Whether the turn is now another person's at this screen, who has yet to press Begin Turn.
func _hands_off() -> bool:
	return Session.engine.active_player() != viewer and _humans().size() > 1 \
		and not Session.engine.is_ai_turn() and not Session.engine.is_claude_turn() \
		and not Session.engine.is_remote_turn()


func _after(events: Array) -> void:
	_capture_sound(events)
	_monk_sound(events)
	if not events.is_empty():
		ui_event.emit("events", {"events": events})
	for e in events:
		if e is Dictionary:
			if e.has("ResearchCompleted"):
				hud.show_toast("Research complete: " + pretty(e.ResearchCompleted.tech_id))
			elif e.has("AgeAdvanced"):
				var age: String = e.AgeAdvanced.new_age
				var msg := "%s reached %s" % [player_name(int(e.AgeAdvanced.player_id)), Ui.age_name(age)]
				var quote := LibraryView.age_quote(age)
				hud.show_toast(msg + ("\n" + quote if quote != "" else ""))
			elif e.has("UnitConverted"):
				hud.show_toast("Unit converted")
			elif e.has("AmbushStop"):
				hud.show_toast("Ambush! The move was stopped.", true)
	refresh()


func end_turn() -> void:
	if busy or ai_running or claude_running or remote_running:
		return
	_clear_selection()
	ui_event.emit("end_turn", {})
	var r := Session.submit("EndTurn")
	if not r.ok:
		hud.show_toast(str(r.error), true)
		return
	# A new Town Center or Mill captures as its owner's turn starts.
	_capture_sound(r.events)
	_turn_passed()


## Someone ended their turn: an AI plays next, or a human (after a hand-off screen when the
## seat changes between humans).
func _turn_passed() -> void:
	Session.autosave()
	view = Session.view(viewer)
	if view.outcome != null:
		refresh()
		return
	# The mission script has something to say first; the turn carries on once it is answered.
	if _dialog_open():
		script_dialog.pass_deferred = true
		refresh()
		return
	if Session.engine.is_ai_turn():
		_start_ai()
		return
	if Session.engine.is_claude_turn():
		_start_claude()
		return
	if Session.engine.is_remote_turn():
		_start_remote()
		return
	var next := Session.engine.active_player()
	if next != viewer and _humans().size() > 1:
		_show_handoff(next)
	else:
		viewer = next
		begin_turn()


## The hand-off screen before `next`'s turn. It blacks out the map, unless both players see all
## of it anyway (no fog of war or Blackmap).
func _show_handoff(next: int) -> void:
	var open := _sees_all(view)
	viewer = next
	if open and _sees_all(Session.view(next)):
		refresh()
		hud.show_handoff(next, int(view.round), false)
		return
	# The next player must not see the end of this one's moves.
	board.finish_walks()
	fog.set_hidden(true)
	hud.show_handoff(next, int(view.round))


func _sees_all(v: Dictionary) -> bool:
	return String(v.visibility).count("V") == String(v.visibility).length()


func _dialog_open() -> bool:
	var m = view.get("mission")
	return script_dialog != null and m is Dictionary and m.get("script") is Dictionary \
		and m.script.dialog != null


## The player answered the mission script: carry on with whatever was waiting on it.
func after_dialog(events: Array) -> void:
	_after(events)
	if _dialog_open():
		return
	if script_dialog.pass_deferred:
		script_dialog.pass_deferred = false
		_turn_passed()
	elif Session.engine.is_ai_turn() and not ai_running:
		_start_ai()


func _start_ai() -> void:
	ai_running = true
	_ai_wait = 0.0
	_ai_hold = false
	_ai_finishing = false
	_clear_selection()
	refresh()
	hud.update_ai_bar(true)
	hud.show_toast("%s is playing" % player_name(Session.engine.active_player()))


func _start_claude() -> void:
	claude_running = true
	_clear_selection()
	refresh()
	hud.set_status(_claude_status([]))


func _start_remote() -> void:
	remote_running = true
	_clear_selection()
	refresh()
	hud.set_status(_remote_status([]))


## One AI command per frame, so the screen follows its turn. Claude Code is served every frame:
## it may ask about the match at any time, and on its turn its orders play out here.
func _process(delta: float) -> void:
	_cursor_held(delta)
	if not Session.claude_seats.is_empty() and not busy:
		_poll_claude()
	if Session.is_online() and not busy:
		_poll_net()
	# The player's last moves finish walking before the AI plays.
	if not ai_running or busy or _ai_hold or board.walking():
		return
	if _ai_wait > 0.0:
		_ai_wait -= delta
		return
	var hold: float = Session.AI_SPEEDS[Session.ai_speed()][1]
	if _ai_finishing:
		hold = 0.0
	var before := {} if hold == 0.0 else Session.view(viewer)
	var r := Session.ai_step()
	if r.get("failure") != null:
		# The RL sidecar failed: its seats are now played by hand.
		Session.rl_seats = []
		hud.show_toast(str(r.failure), true)
	hud.set_ai_progress(r.get("progress"))
	if r.ended or not Session.engine.is_ai_turn():
		ai_running = false
		_ai_hold = false
		hud.update_ai_bar(false)
		_capture_sound(r.events)
		_turn_passed()
		return
	if hold == 0.0:
		if not r.events.is_empty():
			_after(r.events)
		return
	var after := Session.view(viewer)
	if _ai_seen(before) == _ai_seen(after):
		# Nothing the viewer can see changed (research, or a move in the fog): straight on.
		if not r.events.is_empty():
			_after(r.events)
		return
	busy = true
	await _show_ai_command(r.get("command"), before, after)
	busy = false
	_after(r.events)
	if not ai_running:
		return
	if hold < 0.0 and not _ai_finishing:
		_ai_hold = true
		hud.update_ai_bar(true, true)
	else:
		_ai_wait = hold


## What of the board the viewer sees: the units and buildings in sight, where they are and
## their HP. An AI command that leaves it the same is not held for.
func _ai_seen(v: Dictionary) -> String:
	var parts := PackedStringArray()
	for u in v.units:
		parts.append("u%d:%d,%d,%d,%d" % [int(u.id), int(u.x), int(u.y), int(u.hp), int(u.owner)])
	for b in v.buildings:
		parts.append("b%d:%d,%d" % [int(b.id), int(b.get("hp", 0)), int(b.get("owner", -1))])
	return ",".join(parts)


## Plays an AI command on the board as a player's would look: a move walks its path, an
## attack strikes (and the counter-strike, when the attacker lost HP). `before` and `after`:
## the viewer's view either side of it. The camera follows the action when it is off screen.
func _show_ai_command(cmd, before: Dictionary, after: Dictionary) -> void:
	if not cmd is Dictionary or cmd.is_empty():
		return
	var kind: String = cmd.keys()[0]
	var c = cmd[kind]
	if kind == "MoveUnit":
		var id := int(c.unit_id)
		var path: Array = []
		for p in c.path:
			path.append([int(p.x), int(p.y)])
		if path.is_empty():
			return
		var node: Node2D = board.unit_nodes.get(id)
		if node == null:
			# Came out of the fog: look where it stands.
			if _find_by_id(after.units, id) != null:
				_follow(Vector2(path[-1][0], path[-1][1]) * T)
			return
		# Only a path the viewer sees all of is walked; otherwise the unit just moves.
		for p in path:
			if _seen_in(before, p) or _seen_in(after, p):
				continue
			return
		_follow(Vector2(path[-1][0], path[-1][1]) * T)
		node.walk(path)
		await node.arrived
	elif kind == "Attack":
		var attacker_unit = _find_by_id(before.units, int(c.attacker_id))
		var target_id := -1
		var target_before = null
		var target_after = null
		if c.target.has("Unit"):
			target_id = int(c.target.Unit)
			target_before = _find_by_id(before.units, target_id)
			target_after = _find_by_id(after.units, target_id)
		elif c.target.has("Building"):
			target_before = _find_by_id(before.buildings, int(c.target.Building))
			target_after = _find_by_id(after.buildings, int(c.target.Building))
		if attacker_unit == null and target_before == null:
			return
		var attacker: Node2D = board.unit_nodes.get(int(c.attacker_id))
		var defender: Node2D = board.unit_nodes.get(target_id)
		var attacker_pos := Vector2(attacker_unit.x, attacker_unit.y) * T if attacker_unit != null else Vector2.ZERO
		var target_pos := Vector2(target_before.x, target_before.y) * T if target_before != null else attacker_pos
		if attacker_unit == null:
			attacker_pos = target_pos
		_follow(target_pos)
		var attacker_after = _find_by_id(after.units, int(c.attacker_id))
		var attacker_loss := 0
		if attacker_unit != null:
			attacker_loss = (int(attacker_after.hp) if attacker_after != null else 0) - int(attacker_unit.hp)
		var defender_loss := 0
		if target_before != null:
			defender_loss = (int(target_after.hp) if target_after != null else 0) - int(target_before.hp)
		var length := _strike(attacker, attacker, target_pos, attacker_pos, 0, defender_loss)
		if attacker_loss != 0:
			await get_tree().create_timer(COUNTER_DELAY).timeout
			length = maxf(length - COUNTER_DELAY, _strike(defender, attacker, target_pos, attacker_pos, attacker_loss, 0))
		await get_tree().create_timer(maxf(length, 0.45)).timeout
	else:
		# Anything else (training, building, healing, …): look where it happened.
		for u in after.units:
			if _find_by_id(before.units, int(u.id)) == null:
				_follow(Vector2(u.x, u.y) * T)
				return


func _find_by_id(list: Array, id: int):
	for e in list:
		if int(e.id) == id:
			return e
	return null


func _seen_in(v: Dictionary, p: Array) -> bool:
	var w := int(terrain.width)
	var i := int(p[1]) * w + int(p[0])
	return i >= 0 and i < String(v.visibility).length() and String(v.visibility)[i] == "V"


## Pans the camera to `world` if it is off screen (or near the edge).
func _follow(world: Vector2) -> void:
	var size := get_viewport().get_visible_rect().size / camera.zoom
	var view_rect := Rect2(camera.target() - size / 2, size).grow(-T)
	if not view_rect.has_point(world + Vector2(T, T) / 2):
		camera.focus(world)


## Step mode's Next: the AI plays on to its next command the viewer can see.
func ai_next() -> void:
	if not _ai_hold:
		return
	_ai_hold = false
	hud.update_ai_bar(true)


## Finish Turn: the rest of the AI's turn plays at once.
func ai_finish() -> void:
	_ai_finishing = true
	_ai_hold = false
	_ai_wait = 0.0
	hud.update_ai_bar(true, false, true)


## The AI bar's speed changed: out of Step mode, a held command goes on.
func ai_speed_changed() -> void:
	if Session.AI_SPEEDS[Session.ai_speed()][1] >= 0.0:
		_ai_hold = false
	_ai_wait = minf(_ai_wait, Session.AI_SPEEDS[Session.ai_speed()][1])
	hud.update_ai_bar(ai_running, _ai_hold, _ai_finishing)


func _poll_claude() -> void:
	var r := Session.claude_poll()
	for s in r.said:
		hud.show_speech("%s: %s" % [player_name(int(s.player)), s.text])
	if not r.events.is_empty():
		_after(r.events)
	if not claude_running:
		return
	if Session.engine.is_claude_turn():
		hud.set_status(_claude_status(r.connected))
	else:
		claude_running = false
		hud.set_status("")
		_turn_passed()


## Online: what the other machines sent. A remote turn ends when their EndTurn arrives.
func _poll_net() -> void:
	var r := Session.net_poll()
	for line in r.log:
		hud.show_toast(str(line), r.lost)
	if r.lost and not _net_lost:
		_net_lost = true
		hud.set_status("Lost the connection to the host. Quit to the main menu and join again to carry on.")
	if not r.events.is_empty():
		_after(r.events)
	elif r.resynced or r.get("names") is Array:
		refresh()
	if not remote_running and not claude_running and Session.is_hosting():
		_show_waiting(r.connected)
	if not remote_running or _net_lost:
		return
	if Session.engine.is_remote_turn():
		hud.set_status(_remote_status(r.connected))
	else:
		remote_running = false
		hud.set_status("")
		_turn_passed()


## Hosting, on the host's own turns: how to join stays on the status line until every online
## seat has a player.
var _waiting_status := ""
func _show_waiting(connected: Array) -> void:
	var missing := []
	for p in Session.online_seats:
		if not connected.has(p) and not connected.has(float(p)):
			missing.append(Session.display_name(int(p)))
	var text := ""
	if not missing.is_empty():
		text = "Hosting online, waiting for %s to join. %s" % [", ".join(missing), Session.join_hint()]
	if text != _waiting_status:
		_waiting_status = text
		hud.set_status(text)


## The status line while a seat on another machine has its turn. `connected` (hosting): the
## remote seats with a player connected.
func _remote_status(connected: Array) -> String:
	var p := Session.engine.active_player()
	if Session.net_player >= 0 or connected.has(p) or connected.has(float(p)):
		return "%s is playing…" % player_name(p)
	return "Waiting for %s to join. %s" % [player_name(p), Session.join_hint()]


## The status line for a Claude seat's turn. `connected`: the seats Claude Code is connected to.
func _claude_status(connected: Array) -> String:
	var p := Session.engine.active_player()
	for c in connected:
		if int(c) == p:
			return "%s is thinking…" % player_name(p)
	return "%s is waiting for Claude Code: in this project's folder run claude, then type /play" % player_name(p)


## Whether the person at the screen may act now.
func my_turn() -> bool:
	return int(view.active_player) == viewer and view.outcome == null and not ai_running and not claude_running and not remote_running


## Own units that have neither moved nor acted this turn (and can: not newly trained).
func ready_units() -> Array:
	return view.units.filter(func(u): return int(u.owner) == viewer and not u.has_moved and not u.has_acted and not u.newly_trained)


## Seats a person plays, in seat order.
func _humans() -> Array:
	var out := []
	for p in view.get("players", []):
		if not p.get("is_ai", false) and not Session.is_claude_seat(int(p.id)) \
				and not Session.is_remote_seat(int(p.id)):
			out.append(int(p.id))
	return out


## The next hotseat player is ready: show their view.
func begin_turn() -> void:
	_unit_round_stale = true
	fog.set_hidden(false)
	refresh()
	# Hotseat: what this player captured as their turn started.
	_capture_sound(_handoff_events)
	_handoff_events = []
	ui_event.emit("turn_started", {"round": int(view.round)})
	# A mission script may have pointed the camera somewhere.
	if script_dialog == null or not script_dialog.refocus():
		_focus_on_own()
	if script_dialog != null:
		script_dialog.snapshot_morning()
	sound.play()


func _focus_on_own() -> void:
	var tc = null
	for b in view.buildings:
		if int(b.owner) == viewer and b.kind == "TOWN_CENTER":
			tc = b
			break
	if tc:
		camera.focus(Vector2(tc.x, tc.y) * T, true)
		return
	for u in view.units:
		if int(u.owner) == viewer:
			camera.focus(Vector2(u.x, u.y) * T, true)
			return


# --- Input -----------------------------------------------------------------------------------

func _unhandled_input(event: InputEvent) -> void:
	if hud.overlay != null:
		return
	# Step mode: Space / Enter plays the AI's next command.
	if _ai_hold and not _dialog_open() and (event.is_action_pressed("map_select") \
			or event.is_action_pressed("ui_accept")):
		get_viewport().set_input_as_handled()
		ai_next()
		return
	# A mission script's line is open: answer it first (the camera rig still pans and zooms).
	if _dialog_open() and (event is InputEventMouseButton or event is InputEventKey \
			or event is InputEventJoypadButton):
		return
	if event is InputEventMouseMotion:
		var t := _tile_at(event.position)
		if board.cursor_active or t != board.hover_tile:
			board.hover_tile = t
			board.cursor_active = false
			if t.x >= 0:
				board.cursor_tile = t
			board.queue_redraw()
		return
	if event is InputEventMouseButton and event.pressed and event.button_index == MOUSE_BUTTON_LEFT:
		get_viewport().gui_release_focus()
		hud.side_focus_wanted = false
		_click(_tile_at(event.position))
		return
	# Checked before map_select: Shift+Enter ends the turn, plain Enter selects.
	var handled := true
	if event.is_action_pressed("end_turn"):
		_unfocus()
		if hud.end_turn_button.disabled:
			handled = false
		else:
			hud.show_end_turn_confirm()
	elif event.is_action_pressed("ui_cancel"):
		# Just after a move, Back takes it back (the Undo Move button), rather than confirming it.
		if actions.get("can_undo", false) and not busy and not ai_running and not claude_running and not remote_running:
			_unfocus()
			undo_move()
		elif get_viewport().gui_get_focus_owner() != null:
			_unfocus()
		elif not selection.is_empty() or build_choice != null:
			_leave_unit()
			_clear_selection()
		else:
			hud.show_game_menu()
	elif event.is_action_pressed("map_select"):
		# A focused button that did not take it (a disabled one) keeps the focus.
		if get_viewport().gui_get_focus_owner() == null:
			_cursor_select()
	elif event.is_action_pressed("next_unit"):
		_unfocus()
		cursor_next_ready_unit()
	elif event.is_action_pressed("cycle_layer"):
		_unfocus()
		cycle_layer()
	elif event.is_action_pressed("research_menu"):
		hud.show_research()
	elif event.is_action_pressed("empire_review"):
		hud.show_empire_review()
	elif event.is_action_pressed("game_menu"):
		hud.show_game_menu()
	elif event.is_action_pressed("controls_help"):
		hud.show_controls()
	else:
		handled = false
	if handled:
		get_viewport().set_input_as_handled()


## For Session's menu-focus fallback: the map takes the arrow keys and Enter while no overlay
## is open.
func map_has_input() -> bool:
	return hud.overlay == null


## Back from the side panel's buttons to the map.
func _unfocus() -> void:
	hud.side_focus_wanted = false
	get_viewport().gui_release_focus()


# --- Keyboard / controller cursor --------------------------------------------------------------

const CURSOR_DELAY := 0.28
const CURSOR_REPEAT := 0.07
var _cursor_dir := Vector2i.ZERO
var _cursor_wait := 0.0


## The arrow keys / d-pad / left stick, held: one step, then repeats after a pause.
func _cursor_held(delta: float) -> void:
	if hud.overlay != null or get_viewport().gui_get_focus_owner() != null:
		_cursor_dir = Vector2i.ZERO
		return
	var d := Vector2i(
		int(Input.is_action_pressed("map_right")) - int(Input.is_action_pressed("map_left")),
		int(Input.is_action_pressed("map_down")) - int(Input.is_action_pressed("map_up")))
	if d == Vector2i.ZERO:
		_cursor_dir = d
		return
	if d != _cursor_dir:
		_cursor_dir = d
		_cursor_wait = CURSOR_DELAY
		_step_cursor(d)
		return
	_cursor_wait -= delta
	if _cursor_wait <= 0.0:
		_cursor_wait = CURSOR_REPEAT
		_step_cursor(d)


func _step_cursor(d: Vector2i) -> void:
	var t: Vector2i = board.cursor_tile
	if t.x < 0:
		# First use: start from the selection, or the middle of the screen.
		t = board.selected_tile if board.selected_tile.x >= 0 else _tile_at(get_viewport().get_visible_rect().size / 2)
		if t.x < 0:
			t = Vector2i(int(terrain.width) / 2, int(terrain.height) / 2)
	elif board.cursor_active:
		t += d
	if terrain.get("wrap_x", false):
		t.x = posmod(t.x, int(terrain.width))
	t = t.clamp(Vector2i.ZERO, Vector2i(int(terrain.width) - 1, int(terrain.height) - 1))
	_set_cursor(t, true)


func _set_cursor(t: Vector2i, follow: bool) -> void:
	if t.x < 0:
		return
	board.cursor_tile = t
	board.cursor_active = true
	board.hover_tile = Vector2i(-1, -1)
	board.queue_redraw()
	if follow:
		camera.keep_in_view((Vector2(t) + Vector2(0.5, 0.5)) * T)


## Enter / A: acts on the cursor tile as a click would. On the selection itself it opens the
## selection's action buttons in the side panel instead.
func _cursor_select() -> void:
	var t: Vector2i = board.cursor_tile
	if not board.cursor_active or t.x < 0:
		_step_cursor(Vector2i.ZERO)
		return
	if t == board.selected_tile and not selection.is_empty() and build_choice == null \
			and not targets.has(Board.key(t.x, t.y)) and hud.focus_side():
		return
	_click(t)


## Q / LB: the next of the cursor tile's layers — its unit, its building, its terrain.
func cycle_layer() -> void:
	var t: Vector2i = board.cursor_tile if board.cursor_active else board.selected_tile
	if busy or t.x < 0:
		return
	var k := Board.key(t.x, t.y)
	var layers := []
	var u = board.unit_at.get(k)
	var b = board.building_at.get(k)
	if u != null:
		layers.append({"unit": int(u.id)})
	if b != null:
		layers.append({"building": int(b.id)})
	if view.visibility[t.y * int(terrain.width) + t.x] != "B":
		layers.append({})
	if layers.is_empty():
		return
	var current := -1
	if board.selected_tile == t:
		current = layers.find(selection)
	var next: Dictionary = layers[(current + 1) % layers.size()]
	_set_cursor(t, false)
	if next.is_empty():
		_show_terrain(t)
	else:
		_select(next, t)


func _tile_at(screen: Vector2) -> Vector2i:
	# The board's own space: on a wrapping map the board sits in a shifted, repeated strip.
	var world := board.get_global_transform_with_canvas().affine_inverse() * screen
	var t := Vector2i(floori(world.x / T), floori(world.y / T))
	if terrain.get("wrap_x", false):
		t.x = posmod(t.x, int(terrain.width))
	if t.x < 0 or t.y < 0 or t.x >= int(terrain.width) or t.y >= int(terrain.height):
		return Vector2i(-1, -1)
	return t


func _click(t: Vector2i) -> void:
	if busy or t.x < 0:
		return
	var k := Board.key(t.x, t.y)
	if targets.has(k):
		var kind: String = targets[k][0]
		var action: Dictionary = targets[k][1]
		match kind:
			"move":
				_do_move(action)
			"attack":
				hud.show_battle_preview(actions.info, action)
			"fire":
				confirm_fire(action)
			"build":
				build_choice = null
				submit_action(action)
			_:
				submit_action(action)
		return
	if build_choice != null:
		build_choice = null
		_show_targets()
		return
	var u = board.unit_at.get(k)
	var b = board.building_at.get(k)
	# The selected unit's own tile, clicked again, is a move that stays put (a building
	# under it is selected instead; the Confirm button still stays).
	if u != null and b == null and selection.get("unit") == int(u.id) \
			and actions.get("stay") != null:
		stay_unit()
		return
	if u != null and not (selection.get("unit") == int(u.id) and b != null):
		_select({"unit": int(u.id)}, t)
	elif b != null:
		_select({"building": int(b.id)}, t)
	else:
		_show_terrain(t)


## Selects the tile itself: its terrain in the side panel, if it has been seen.
func _show_terrain(t: Vector2i) -> void:
	_leave_unit()
	_clear_selection()
	board.selected_tile = t
	var name: String = terrain_layer.terrain_at(t)
	var visible: bool = view.visibility[t.y * int(terrain.width) + t.x] != "B"
	if visible:
		hud.show_tile(name, terrain_records.get(name, {}))
	board.queue_redraw()


func _select(sel: Dictionary, t: Vector2i) -> void:
	var fresh := sel != selection
	if fresh:
		_leave_unit()
	selection = sel
	build_choice = null
	board.selected_tile = t
	_reselect()
	# A unit that is done for the turn, or another player's, shows for a moment how far it
	# would reach: over the tiles this player has seen, so the flash reveals no Blackmap.
	var reach: Array = actions.get("range", []).filter(func(t):
		return view.visibility[int(t[1]) * int(terrain.width) + int(t[0])] != "B")
	if not reach.is_empty():
		board.flash(reach, MOVE_COLOR)
	if fresh and sel.has("unit"):
		var u = _view_unit(int(sel.unit))
		if u != null and int(u.owner) == viewer and my_turn():
			Audio.unit_voice(u, "select")


## Deselecting a unit that has moved ends its turn: moving and acting are one order
## (REQUIREMENTS.md §7.8), so it cannot come back to act later.
func _leave_unit() -> void:
	var confirm = actions.get("confirm")
	if confirm == null or busy or ai_running or claude_running or remote_running:
		return
	selection = {}
	actions = {}
	var r := Session.submit(confirm)
	if not r.ok:
		hud.show_toast(str(r.error), true)
	else:
		ui_event.emit("submitted", command_info(confirm))
	# What the kept move found: a Ruin's tech, say.
	_after(r.events)


## The Confirm button: the selected unit's move stands and its turn is over.
func confirm_unit() -> void:
	if submit_action({"command": actions.get("confirm")}):
		_clear_selection()


## Confirm on a unit that has not moved, or a second click on its tile: it stays where it is
## and its turn is over.
func stay_unit() -> void:
	if actions.get("stay") != null and submit_action({"command": actions.stay}):
		_clear_selection()


## Keep Move: a move onto a tile the player does not see keeps it (no undo) and shows what
## the unit sees from there, leaving it free to act (REQUIREMENTS.md §7.8).
func keep_move() -> void:
	if busy or ai_running or claude_running or remote_running:
		return
	var r := Session.keep_move()
	if not r.ok:
		hud.show_toast(str(r.error), true)
	_after(r.events)
	refresh()


## The Undo button: takes the selected unit's move back, so it can move again.
func undo_move() -> void:
	if busy or ai_running or claude_running or remote_running or not Session.undo_move():
		return
	refresh()
	_unfocus()


func _reselect() -> void:
	if selection.has("unit"):
		actions = Session.unit_actions(selection.unit, viewer)
		if actions.is_empty():
			_clear_selection()
			return
		var u = _view_unit(selection.unit)
		if u == null:
			_clear_selection()
			return
		board.selected_tile = Vector2i(int(u.x), int(u.y))
		hud.show_unit(actions, _seen_terrain(board.selected_tile))
		ui_event.emit("selected", {"unit": u, "actions": actions})
	else:
		actions = Session.building_actions(selection.building, viewer)
		if actions.is_empty():
			_clear_selection()
			return
		hud.show_building(actions, _seen_terrain(board.selected_tile))
		ui_event.emit("selected", {"building": actions.info, "actions": actions})
	_show_targets()


## The terrain at `t`, or "" on a tile the player has never seen (one a pending move stands on).
func _seen_terrain(t: Vector2i) -> String:
	if view.visibility[t.y * int(terrain.width) + t.x] == "B":
		return ""
	return terrain_layer.terrain_at(t)


func _view_unit(id: int):
	for u in view.units:
		if int(u.id) == id:
			return u
	return null


func _show_targets() -> void:
	targets.clear()
	var h := {}
	if build_choice != null:
		for o in build_choice.options:
			var k := Board.key(o.x, o.y)
			targets[k] = ["build", o]
			h[k] = BUILD_COLOR
	elif actions.has("moves"):
		for m in actions.moves:
			var k := Board.key(m.x, m.y)
			targets[k] = ["move", m]
			h[k] = MOVE_COLOR
		for group in [["merges", MERGE_COLOR], ["converts", CONVERT_COLOR], ["heals", HEAL_COLOR], ["attacks", ATTACK_COLOR]]:
			for a in actions[group[0]]:
				for tile in a.tiles:
					var k := Board.key(tile[0], tile[1])
					targets[k] = [group[0].trim_suffix("s"), a]
					h[k] = group[1]
	elif actions.has("fires"):
		for a in actions.fires:
			for tile in a.tiles:
				var k := Board.key(tile[0], tile[1])
				targets[k] = ["fire", a]
				h[k] = ATTACK_COLOR
	board.set_vision(actions.get("info", {}).get("vision") if selection.has("unit") else null)
	board.set_highlights(h)


func _clear_selection() -> void:
	selection = {}
	actions = {}
	build_choice = null
	targets.clear()
	board.selected_tile = Vector2i(-1, -1)
	board.set_vision(null)
	board.set_highlights({})
	hud.clear_side()


## The builder picked a building from the panel: place it at once if there is one spot,
## otherwise highlight the spots.
func choose_build(b: Dictionary) -> void:
	if b.get("too_close") != null:
		# The error says so; the tiles ruled out blink.
		var error := str(b.error)
		hud.show_toast(error[0].to_upper() + error.substr(1), true)
		board.flash(b.too_close, ATTACK_COLOR, 3)
	elif b.options.size() == 1:
		submit_action(b.options[0])
	elif b.options.size() > 1:
		build_choice = b
		_show_targets()
		hud.show_toast("Choose where to place the " + b.name)
		if get_viewport().gui_get_focus_owner() != null:
			_unfocus()
			_set_cursor(Vector2i(int(b.options[0].x), int(b.options[0].y)), true)


## The move takes effect at once, so the player can confirm it or give the next order while the
## unit is still walking.
func _do_move(m: Dictionary) -> void:
	var node: Node2D = board.unit_nodes.get(int(selection.unit))
	var r := Session.submit_move(m.command)
	if not r.ok:
		hud.show_toast(str(r.error), true)
		refresh()
		return
	board.set_vision(null)
	board.set_highlights({})
	var u = _view_unit(int(selection.unit))
	if u != null:
		Audio.unit_voice(u, "move")
	ui_event.emit("moved", {"kind": u.kind if u else "", "to": [int(m.x), int(m.y)]})
	if node != null:
		node.walk(m.path)
	_after(r.events)


func confirm_attack(a: Dictionary) -> void:
	var attacker: Node2D = board.unit_nodes.get(int(selection.unit))
	var tile: Array = a.tiles[0]
	var target_pos := Vector2(tile[0], tile[1]) * T
	var r := Session.submit(a.command)
	if not r.ok:
		hud.show_toast(str(r.error), true)
		refresh()
		return
	ui_event.emit("submitted", command_info(a.command))
	var attacker_unit = _view_unit(int(selection.unit))
	if attacker_unit != null:
		Audio.unit_voice(attacker_unit, "attack")
	busy = true
	if attacker and attacker.moving:
		await attacker.arrived
	var defender = board.unit_nodes.get(int(a.target.get("unit", -1)))
	var attacker_pos: Vector2 = attacker.position if attacker else target_pos
	# The first striker, then the other side's strike after a beat (the original's 0.35 s).
	var first = defender if a.defender_first else attacker
	var second = attacker if a.defender_first else (defender if a.countered else null)
	var attacker_loss := int(a.attacker_hp) - int(a.breakdown.attacker.current_hp)
	var defender_loss := int(a.defender_hp) - int(a.breakdown.defender.current_hp)
	var length := _strike(first, attacker, target_pos, attacker_pos, attacker_loss, defender_loss)
	if second:
		await get_tree().create_timer(COUNTER_DELAY).timeout
		length = maxf(length - COUNTER_DELAY, _strike(second, attacker, target_pos, attacker_pos, attacker_loss, defender_loss))
	await get_tree().create_timer(maxf(length, 0.45)).timeout
	busy = false
	_after(r.events)


## A Tower, Castle or Town Center fires: a spark on the target and its HP change. No counter.
func confirm_fire(a: Dictionary) -> void:
	var tile: Array = a.tiles[0]
	var target_pos := Vector2(tile[0], tile[1]) * T
	var r := Session.submit(a.command)
	if not r.ok:
		hud.show_toast(str(r.error), true)
		refresh()
		return
	busy = true
	_spark(target_pos)
	_float_text(target_pos, int(a.defender_hp) - int(a.target.hp))
	await get_tree().create_timer(0.45).timeout
	busy = false
	_after(r.events)


## One side's strike: its animation, and a spark and the HP change on the side it hits.
func _strike(striker, attacker, target_pos: Vector2, attacker_pos: Vector2, attacker_loss: int, defender_loss: int) -> float:
	var hits_defender: bool = striker == attacker
	var hit_pos := target_pos if hits_defender else attacker_pos
	var length := 0.0
	if striker:
		length = striker.strike(hit_pos)
	_spark(hit_pos)
	_float_text(hit_pos, defender_loss if hits_defender else attacker_loss)
	return length


func _float_text(at: Vector2, delta: int) -> void:
	if delta == 0:
		return
	var l := Label.new()
	l.text = "%+d" % delta
	l.add_theme_font_size_override("font_size", 22)
	l.add_theme_color_override("font_color", Color("ff5a4a") if delta < 0 else Color("7ae07a"))
	l.add_theme_color_override("font_outline_color", Color.BLACK)
	l.add_theme_constant_override("outline_size", 6)
	l.position = at + Vector2(16, 0)
	l.z_index = 10
	board.add_child(l)
	var tw := l.create_tween()
	tw.tween_property(l, "position:y", at.y - 36, 0.8)
	tw.parallel().tween_property(l, "modulate:a", 0.0, 0.8)
	tw.tween_callback(l.queue_free)


func _spark(at: Vector2) -> void:
	var s := Sprite2D.new()
	s.texture = Art.tex("res://Assets/VFX/VFX_Star_Spike.png")
	s.position = at + Vector2(T, T) / 2
	s.scale = Vector2.ONE * 0.05
	s.z_index = 9
	board.add_child(s)
	var tw := s.create_tween()
	tw.tween_property(s, "scale", Vector2.ONE * 0.16, 0.18)
	tw.parallel().tween_property(s, "modulate:a", 0.0, 0.35)
	tw.tween_callback(s.queue_free)


## The units Tab / RB and Next Unit go through: ids, nearest first to the tile that was selected
## when the list was made; where in it they are; and that tile.
var _unit_round: Array = []
var _unit_round_at := -1
var _unit_round_from := Vector2i.ZERO
## The player moved the camera since the list was made: make a new one.
var _unit_round_stale := true


## The next own unit that has neither moved nor acted, or null. The list is made again after any
## camera movement by the player, or when they have picked another tile while the last unit still
## waits for orders; otherwise it runs to its end and starts over.
func _next_ready_unit():
	var ready := {}
	for u in ready_units():
		ready[int(u.id)] = u
	if ready.is_empty():
		return null
	var here := _cycle_origin()
	var last = ready.get(_unit_round[_unit_round_at]) if _unit_round_at >= 0 else null
	if _unit_round_stale or _unit_round_at < 0 \
			or (last != null and here != Vector2i(int(last.x), int(last.y))):
		_start_unit_round(ready, here)
	for lap in 2:
		while _unit_round_at + 1 < _unit_round.size():
			_unit_round_at += 1
			if ready.has(_unit_round[_unit_round_at]):
				return ready[_unit_round[_unit_round_at]]
		_start_unit_round(ready, _unit_round_from)
	return null


## Lists `ready` by distance from `from`; a unit on that very tile, already looked at, comes last.
func _start_unit_round(ready: Dictionary, from: Vector2i) -> void:
	var far := {}
	for id in ready:
		var d := _tile_distance(from, Vector2i(int(ready[id].x), int(ready[id].y)))
		far[id] = d if d > 0 else 1 << 30
	_unit_round = ready.keys()
	_unit_round.sort_custom(func(a, b): return far[a] < far[b] if far[a] != far[b] else a < b)
	_unit_round_at = -1
	_unit_round_from = from
	_unit_round_stale = false


## The tile the player is at: the cursor or the selection, or the middle of the screen when they
## have panned away from it.
func _cycle_origin() -> Vector2i:
	var t: Vector2i = board.cursor_tile if board.cursor_active else board.selected_tile
	var middle := Vector2i((camera.target() / T).floor())
	if terrain.get("wrap_x", false):
		middle.x = posmod(middle.x, int(terrain.width))
	if t.x < 0:
		return middle
	var half: Vector2 = get_viewport().get_visible_rect().size / camera.zoom / 2.0 / T
	var off := Vector2(_tile_offset(middle, t)).abs()
	return t if off.x <= half.x and off.y <= half.y else middle


## From `a` to `b`, the short way round on a map that wraps.
func _tile_offset(a: Vector2i, b: Vector2i) -> Vector2i:
	var d := b - a
	if terrain.get("wrap_x", false):
		var w := int(terrain.width)
		d.x = posmod(d.x + w / 2, w) - w / 2
	return d


func _tile_distance(a: Vector2i, b: Vector2i) -> int:
	var d := _tile_offset(a, b).abs()
	return d.x + d.y


## Tab / RB: puts the cursor on the next own unit that has neither moved nor acted, without
## selecting it (Enter / A does that).
func cursor_next_ready_unit() -> void:
	if hud.overlay != null:
		return
	var u = _next_ready_unit()
	if u == null:
		return
	_set_cursor(Vector2i(int(u.x), int(u.y)), false)
	camera.focus(Vector2(u.x, u.y) * T)


## The Next Unit button: selects the next own unit that has neither moved nor acted.
func select_next_ready_unit() -> void:
	if busy or ai_running or claude_running or remote_running or hud.overlay != null:
		return
	var u = _next_ready_unit()
	if u == null:
		return
	board.cursor_active = false
	board.cursor_tile = Vector2i(int(u.x), int(u.y))
	_select({"unit": int(u.id)}, board.cursor_tile)
	camera.focus(Vector2(u.x, u.y) * T)


# --- Names -----------------------------------------------------------------------------------

func player_name(p: int) -> String:
	for pl in view.get("players", []):
		if int(pl.id) == p:
			var who := ", AI" if pl.get("is_ai", false) else (", Claude" if Session.is_claude_seat(p) else "")
			if who == "" and Session.is_online():
				who = ", online" if Session.is_remote_seat(p) else ", you"
			return "%s (%s%s)" % [Session.display_name(p), pl.civ_name, who]
	return Session.display_name(p)


func pretty(id: String) -> String:
	return Ui.pretty(id)


## "MoveUnit", "EndTurn", …: a command's variant name.
static func command_type(command) -> String:
	if command is Dictionary and not command.is_empty():
		return command.keys()[0]
	return str(command)


## The command's type, and the unit or building kind it names, if any.
static func command_info(command) -> Dictionary:
	var info := {"command": command_type(command), "kind": ""}
	if command is Dictionary and not command.is_empty():
		var body = command.values()[0]
		if body is Dictionary and body.has("kind"):
			info.kind = str(body.kind)
	return info
