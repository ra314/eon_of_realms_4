extends Node
## The match screen: renders the engine's view for the player whose turn it is, turns clicks into
## the commands the engine offers, and passes the turn between hotseat players. AI seats play
## their turns one command per frame, seen through the last human player's eyes; Claude seats
## play theirs through Claude Code, whose requests are served every frame.

const TerrainLayer := preload("res://frontend/game/terrain_layer.gd")
const Board := preload("res://frontend/game/board.gd")
const FogLayer := preload("res://frontend/game/fog_layer.gd")
const CameraRig := preload("res://frontend/game/camera.gd")
const Hud := preload("res://frontend/game/hud.gd")
const Director := preload("res://frontend/tutorial/director.gd")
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
## True while a Claude seat plays its turn (ARCHITECTURE.md §14.13).
var claude_running := false

## The selection: {"unit": id} or {"building": id}, with the engine's actions for it.
var selection := {}
var actions := {}
## "x,y" → [kind, action] for the selected unit's (or chosen building's) tile options.
var targets := {}
var build_choice = null
## The tutorial's advisor, in lessons and when advisor tips are on; null otherwise.
var director: Node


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
	camera.moved.connect(func(zoomed): ui_event.emit("camera", {"zoomed": zoomed}))
	world.add_child(camera)
	hud = Hud.new()
	hud.game = self
	add_child(hud)
	sound.stream = load("res://Assets/notification.wav")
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
	if Session.engine.is_ai_turn() or Session.engine.is_claude_turn():
		if not humans.is_empty():
			viewer = humans[0]
		refresh()
		_focus_on_own()
		if Session.engine.is_ai_turn():
			_start_ai()
		else:
			_start_claude()
	elif humans.size() > 1:
		_focus_on_own()
		fog.set_hidden(true)
		hud.show_handoff(viewer, int(view.round))
	else:
		begin_turn()
	# A map won by holding out (Hannibal's Crossing): say so as the match opens; the day counter
	# keeps showing it.
	if view.get("hold_out") != null and int(view.round) == 1:
		hud.show_toast(hud.hold_out_text(view))


## The advisor: a lesson's script, or the advisor tips in an ordinary game.
func _start_director() -> void:
	var mission = view.get("mission")
	if Session.lesson.is_empty() and mission != null:
		# A lesson loaded from a save.
		for l in Session.lessons():
			if l.id == mission.id:
				Session.lesson = l.duplicate()
				Session.lesson.advisor = true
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
	if view.outcome != null:
		hud.show_results(view.outcome)


## Sends an action's `command` (from the engine) and redraws.
func submit_action(action: Dictionary) -> bool:
	if busy or ai_running or claude_running or action.get("command") == null:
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
		var builder = board.unit_nodes.get(int(cmd.values()[0].builder_id))
		if builder:
			builder.play_once(&"Build")
	_after(r.events)
	return true


func _after(events: Array) -> void:
	if not events.is_empty():
		ui_event.emit("events", {"events": events})
	for e in events:
		if e is Dictionary:
			if e.has("ResearchCompleted"):
				hud.show_toast("Research complete: " + pretty(e.ResearchCompleted.tech_id))
			elif e.has("AgeAdvanced"):
				var age: String = e.AgeAdvanced.new_age
				var msg := "%s reached the %s Age" % [player_name(int(e.AgeAdvanced.player_id)), age]
				var quote := LibraryView.age_quote(age)
				hud.show_toast(msg + ("\n" + quote if quote != "" else ""))
			elif e.has("UnitConverted"):
				hud.show_toast("Unit converted")
			elif e.has("AmbushStop"):
				hud.show_toast("Ambush! The move was stopped.", true)
	refresh()


func end_turn() -> void:
	if busy or ai_running or claude_running:
		return
	_clear_selection()
	ui_event.emit("end_turn", {})
	var r := Session.submit("EndTurn")
	if not r.ok:
		hud.show_toast(str(r.error), true)
		return
	_turn_passed()


## Someone ended their turn: an AI plays next, or a human (after a hand-off screen when the
## seat changes between humans).
func _turn_passed() -> void:
	view = Session.view(viewer)
	if view.outcome != null:
		refresh()
		return
	if Session.engine.is_ai_turn():
		_start_ai()
		return
	if Session.engine.is_claude_turn():
		_start_claude()
		return
	var next := Session.engine.active_player()
	if next != viewer and _humans().size() > 1:
		fog.set_hidden(true)
		hud.show_handoff(next, int(view.round))
		viewer = next
	else:
		viewer = next
		begin_turn()


func _start_ai() -> void:
	ai_running = true
	_clear_selection()
	refresh()
	hud.show_toast("%s is playing" % player_name(Session.engine.active_player()))


func _start_claude() -> void:
	claude_running = true
	_clear_selection()
	refresh()
	hud.set_status(_claude_status([]))


## One AI command per frame, so the screen follows its turn. Claude Code is served every frame:
## it may ask about the match at any time, and on its turn its orders play out here.
func _process(_delta: float) -> void:
	if not Session.claude_seats.is_empty() and not busy:
		_poll_claude()
	if not ai_running or busy:
		return
	var r := Session.ai_step()
	if r.get("failure") != null:
		# The RL sidecar failed: its seats are now played by hand.
		Session.rl_seats = []
		hud.show_toast(str(r.failure), true)
	if r.ended or not Session.engine.is_ai_turn():
		ai_running = false
		_turn_passed()
		return
	if not r.events.is_empty():
		_after(r.events)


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


## The status line for a Claude seat's turn. `connected`: the seats Claude Code is connected to.
func _claude_status(connected: Array) -> String:
	var p := Session.engine.active_player()
	for c in connected:
		if int(c) == p:
			return "%s is thinking…" % player_name(p)
	return "%s is waiting for Claude Code: in this project's folder run claude, then type /play" % player_name(p)


## Seats a person plays, in seat order.
func _humans() -> Array:
	var out := []
	for p in view.get("players", []):
		if not p.get("is_ai", false) and not Session.is_claude_seat(int(p.id)):
			out.append(int(p.id))
	return out


## The next hotseat player is ready: show their view.
func begin_turn() -> void:
	fog.set_hidden(false)
	refresh()
	ui_event.emit("turn_started", {"round": int(view.round)})
	_focus_on_own()
	sound.play()


func _focus_on_own() -> void:
	var tc = null
	for b in view.buildings:
		if int(b.owner) == viewer and b.kind == "TOWN_CENTER":
			tc = b
			break
	if tc:
		camera.focus(Vector2(tc.x, tc.y) * T)
		return
	for u in view.units:
		if int(u.owner) == viewer:
			camera.focus(Vector2(u.x, u.y) * T)
			return


# --- Input -----------------------------------------------------------------------------------

func _unhandled_input(event: InputEvent) -> void:
	if hud.overlay != null:
		return
	if event is InputEventMouseMotion:
		var t := _tile_at(event.position)
		if t != board.hover_tile:
			board.hover_tile = t
			board.queue_redraw()
	elif event is InputEventMouseButton and event.pressed and event.button_index == MOUSE_BUTTON_LEFT:
		_click(_tile_at(event.position))
	elif event.is_action_pressed("ui_cancel"):
		if not selection.is_empty() or build_choice != null:
			_leave_unit()
			_clear_selection()
		else:
			hud.show_game_menu()
	elif event is InputEventKey and event.pressed and event.keycode == KEY_TAB:
		select_next_ready_unit()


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
	if u != null and not (selection.get("unit") == int(u.id) and b != null):
		_select({"unit": int(u.id)}, t)
	elif b != null:
		_select({"building": int(b.id)}, t)
	else:
		_leave_unit()
		_clear_selection()
		board.selected_tile = t
		var name: String = terrain_layer.terrain_at(t)
		var visible: bool = view.visibility[t.y * int(terrain.width) + t.x] != "B"
		if visible:
			hud.show_tile(name, terrain_records.get(name, {}))
		board.queue_redraw()


func _select(sel: Dictionary, t: Vector2i) -> void:
	if sel != selection:
		_leave_unit()
	selection = sel
	build_choice = null
	board.selected_tile = t
	_reselect()
	# A unit that is done for the turn shows, for a moment, how far it would reach.
	if not actions.get("range", []).is_empty():
		board.flash(actions.range, MOVE_COLOR)


## Deselecting a unit that has moved ends its turn: moving and acting are one order
## (REQUIREMENTS.md §7.8), so it cannot come back to act later.
func _leave_unit() -> void:
	var confirm = actions.get("confirm")
	if confirm == null or busy or ai_running or claude_running:
		return
	selection = {}
	actions = {}
	var r := Session.submit(confirm)
	if not r.ok:
		hud.show_toast(str(r.error), true)
	else:
		ui_event.emit("submitted", command_info(confirm))
	refresh()


## The Confirm button: the selected unit's move stands and its turn is over.
func confirm_unit() -> void:
	if submit_action({"command": actions.get("confirm")}):
		_clear_selection()


## The Undo button: takes the selected unit's move back, so it can move again.
func undo_move() -> void:
	if busy or ai_running or claude_running or not Session.undo_move():
		return
	refresh()


func _reselect() -> void:
	if selection.has("unit"):
		actions = Session.unit_actions(selection.unit)
		if actions.is_empty():
			_clear_selection()
			return
		var u = _view_unit(selection.unit)
		if u == null:
			_clear_selection()
			return
		board.selected_tile = Vector2i(int(u.x), int(u.y))
		hud.show_unit(actions, terrain_layer.terrain_at(board.selected_tile))
		ui_event.emit("selected", {"unit": u, "actions": actions})
	else:
		actions = Session.building_actions(selection.building)
		if actions.is_empty():
			_clear_selection()
			return
		hud.show_building(actions, terrain_layer.terrain_at(board.selected_tile))
		ui_event.emit("selected", {"building": actions.info, "actions": actions})
	_show_targets()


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
	board.set_highlights(h)


func _clear_selection() -> void:
	selection = {}
	actions = {}
	build_choice = null
	targets.clear()
	board.selected_tile = Vector2i(-1, -1)
	board.set_highlights({})
	hud.clear_side()


## The builder picked a building from the panel: place it at once if there is one spot,
## otherwise highlight the spots.
func choose_build(b: Dictionary) -> void:
	if b.options.size() == 1:
		submit_action(b.options[0])
	elif b.options.size() > 1:
		build_choice = b
		_show_targets()
		hud.show_toast("Choose where to place the " + b.name)


func _do_move(m: Dictionary) -> void:
	var node: Node2D = board.unit_nodes.get(int(selection.unit))
	var r := Session.submit_move(m.command)
	if not r.ok:
		hud.show_toast(str(r.error), true)
		refresh()
		return
	board.set_highlights({})
	var u = _view_unit(int(selection.unit))
	ui_event.emit("moved", {"kind": u.kind if u else "", "to": [int(m.x), int(m.y)]})
	if node == null:
		_after(r.events)
		return
	busy = true
	node.walk(m.path, func():
		busy = false
		_after(r.events))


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
	busy = true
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


## The Next Unit button (and Tab): selects the next own unit that has neither moved nor acted.
func select_next_ready_unit() -> void:
	if busy or ai_running or claude_running or hud.overlay != null:
		return
	var own: Array = view.units.filter(func(u): return int(u.owner) == viewer and not u.has_moved and not u.has_acted and not u.newly_trained)
	if own.is_empty():
		return
	var start := -1
	for i in own.size():
		if int(own[i].id) == selection.get("unit", -1):
			start = i
	var u: Dictionary = own[(start + 1) % own.size()]
	_select({"unit": int(u.id)}, Vector2i(int(u.x), int(u.y)))
	camera.focus(Vector2(u.x, u.y) * T)


# --- Names -----------------------------------------------------------------------------------

func player_name(p: int) -> String:
	for pl in view.get("players", []):
		if int(pl.id) == p:
			var who := ", AI" if pl.get("is_ai", false) else (", Claude" if Session.is_claude_seat(p) else "")
			return "Player %d (%s%s)" % [p + 1, pl.civ_name, who]
	return "Player %d" % (p + 1)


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
