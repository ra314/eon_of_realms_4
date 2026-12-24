extends Node
## Development hook: drives the game from the command line, for screenshots and smoke tests.
##
##   godot --path . -- --autoplay [--map=arabia] [--seed=1] [--age=Dark] [--reveal]
##       [--menu]          screenshot the setup menu instead of starting a match (on --map)
##       [--map_list]      with --menu: open the map list
##       [--starts=A,B,…]  with --menu: seat i chooses start position A, B, … (1-based; 0 random)
##       [--tutorial]      with --menu: open the Tutorial screen ([--glance]: Rules at a glance)
##       [--settings]      with --menu: open the Settings popup
##       [--wait=SECONDS]  with --menu: wait first (the AIs play behind the menu); with
##                         [--players=N] the menu's player count, [--no_heroes] Heroes off
##       [--lesson=ID]     play tutorial lesson ID (e.g. joan1) instead; [--silent] without
##                         the advisor; [--next=N] read N advisor lines first; [--pan] pan the
##                         camera as a player would; [--results=won|lost] show the lesson's end card
##                         ([--retry]: then retry from this morning)
##       [--random=SIDE]   play on a generated SIDE × SIDE map (seed from --seed), with
##                         [--style=Continental|RiverValleys|Highlands|Lakelands|Desert]
##                         [--players=2..4]
##       [--select=KIND]   select the viewer's first unit of KIND (e.g. VILLAGER) or building
##       [--build]         with --select=VILLAGER: open the first building with several spots
##       [--move]          with --select: move the unit to its last offered tile; the move stays
##                         pending (Confirm / Undo Move)
##       [--undo]          with --move: then take the move back
##       [--confirm]       with --move: undo and move again, then confirm, all while the unit
##                         is still walking; the walk must carry on to its end
##       [--preview]       open the battle preview for the first unit that can attack
##       [--library=PAGE]  open the Great Library at PAGE (e.g. KNIGHTS; "" for its opening)
##       [--scores]        open the scoreboard and its graph
##       [--limit=DAYS]    time-limit victory after DAYS days (the results screen shows at the end)
##       [--turns=N]       play N turns through the game screen, each unit taking a random
##                         offered action, then end the turn
##       [--hurry]         with --turns: give the next order without waiting for units to finish
##                         walking, and attack after moving where possible
##       [--ai=DIFFICULTY[:PERSONALITY]]  the last seat is the AI (e.g. --ai=Hard:Attila); its
##                         turns play through the game screen as in a match
##       [--ai_speed=NAME] the AI turns' playback speed (Instant, Fast, Normal, Slow, Step) for
##                         this run only; in Step mode each hold is answered with Next, and
##                         [--stop_at_hold=N] stops at the Nth hold instead (for a screenshot)
##       [--options=fire,walls,wrap,garrison,convert]  switch on optional rules
##       [--online]        host the match online with seat 2 an online player; prints
##                         "HOSTING" (at the engine's fixed port)
##       [--join=ADDRESS]  join a hosted match instead of starting one
##                         (with --online or --join, --turns waits out the other machine's turns
##                         and the end prints "STATE <md5 of the match state>")
##       [--load=FILE]     start from a save file instead of a new match
##       [--autosave]      keep the match's autosave in user://autosaves, as a real game does
##       [--fire[=shoot]]  select the viewer's first building that can fire (and fire)
##       [--overview]      zoom out to the whole map before the screenshot
##       [--focus=X,Y]     centre the camera on tile (X, Y) before the screenshot
##       [--keys=A,B,…]    press input actions in turn, as from a keyboard or controller (e.g.
##                         next_unit,map_select,map_right,research_menu,ui_down,ui_accept);
##                         ACTION*N presses it N times; prints what has focus after each
##       [--names=A,B,…]   seat i's nickname (with --join: this player's)
##       [--shot=out.png]  screenshot at the end
##
## Exits with code 1 if any engine call failed.

var args := {}
## Step mode's holds so far (--ai_speed=Step).
var _holds := 0
var failures := 0
var rng := RandomNumberGenerator.new()


func _ready() -> void:
	for a in OS.get_cmdline_user_args():
		var kv := a.trim_prefix("--").split("=", true, 1)
		args[kv[0]] = kv[1] if kv.size() > 1 else ""
	rng.seed = int(args.get("seed", "1"))
	if args.has("ai_speed"):
		# This run only: the profile on disk keeps the player's choice.
		for i in Session.AI_SPEEDS.size():
			if Session.AI_SPEEDS[i][0] == args.ai_speed:
				Session.profile.ai_speed = i
	_run.call_deferred()


func _frames(n: int) -> void:
	for i in n:
		await get_tree().process_frame


func _run() -> void:
	if args.has("menu"):
		await _frames(5)
		if args.has("random"):
			var menu = get_tree().current_scene
			menu.map_option.select(0)
			menu._on_map_selected(0)
		elif args.has("map"):
			var menu = get_tree().current_scene
			var k: int = menu.maps.find(args.map) + 1
			menu.map_option.select(k)
			menu._on_map_selected(k)
		if args.has("starts"):
			await _frames(1)
			var menu = get_tree().current_scene
			var starts: PackedStringArray = args.starts.split(",")
			for i in min(starts.size(), menu.player_rows.get_child_count()):
				var o: OptionButton = menu.player_rows.get_child(i).get_child(6)
				o.select(int(starts[i]))
				o.item_selected.emit(int(starts[i]))
		if args.has("map_list"):
			get_tree().current_scene.map_option.show_popup()
		if args.has("tutorial"):
			var menu = get_tree().current_scene
			Session.tutorial().veteran = false
			menu._open_tutorial()
			await _frames(3)
			if args.has("glance"):
				menu.get_child(menu.get_child_count() - 1)._show_glance()
		if args.has("settings"):
			var menu = get_tree().current_scene
			menu._open_settings(Button.new())
		if args.has("players"):
			var menu = get_tree().current_scene
			menu.player_count.value = int(args.players)
		if args.has("no_heroes"):
			get_tree().current_scene.checks.heroes_enabled.button_pressed = false
		if args.has("wait"):
			await get_tree().create_timer(float(args.wait)).timeout
			var bg = get_tree().current_scene.background
			if bg != null and not bg.view.is_empty():
				print("BACKGROUND civs %s; day %d, %d units, %d players, heroes %s" % [bg.view.players.map(func(p): return p.civ_name), int(bg.view.round),
					bg.view.units.size(), bg.view.players.size(), bg._config.heroes_enabled])
		await _frames(5)
		_finish()
		return
	var config := {
		"match_id": 1, "seed": int(args.get("seed", "1")), "mode": "Hotseat",
		"map_id": args.get("map", "arabia"), "map_seed": 0,
		"player_configs": [
			{"civ": "FRANKS", "is_ai": false, "personality": null, "difficulty": null, "team": 0},
			{"civ": "BRITONS", "is_ai": false, "personality": null, "difficulty": null, "team": 0},
		],
		"starting_age": args.get("age", "Dark"), "victory_condition": "Conquest",
		"blackmap": not args.has("reveal"), "fog_of_war": not args.has("reveal"),
		"heroes_enabled": true, "civ_specials": true, "random_events": true,
		"bonus_units": false, "garrison_bonus": false, "experiments": [],
		"building_attacks": false, "tc_walls": false, "wrap_map": false, "hero_conversion": false,
	}
	if args.has("limit"):
		config.victory_condition = {"TimeLimit": {"rounds": int(args.limit)}}
	for o in args.get("options", "").split(",", false):
		config[{"garrison": "garrison_bonus", "fire": "building_attacks", "walls": "tc_walls", "wrap": "wrap_map", "convert": "hero_conversion"}[o]] = true
	var err := ""
	var names: Array = Array(args.names.split(",")) if args.has("names") else []
	if args.has("load"):
		var r: Dictionary = JSON.parse_string(Session.engine.load_match(FileAccess.get_file_as_bytes(args.load)))
		if r.ok:
			get_tree().change_scene_to_file(Session.GAME_SCENE)
		else:
			err = "load: " + str(r.error)
	elif args.has("ai"):
		_make_ai(config)
	if args.has("lesson"):
		err = Session.start_lesson(args.lesson, not args.has("silent"))
	elif args.has("random"):
		var side := int(args.random)
		var players := int(args.get("players", "2"))
		var civs := ["FRANKS", "BRITONS", "MONGOLS", "JAPANESE"]
		config.player_configs = []
		for i in players:
			config.player_configs.append({"civ": civs[i], "is_ai": false, "personality": null, "difficulty": null, "team": 0})
		if args.has("ai"):
			_make_ai(config)
		var m := Session.generate_map(config.seed, side, side, players, args.get("style", "Continental"), true)
		if not m.ok:
			_fail("generate_map: " + str(m.error))
			_finish()
			return
		config.map_id = null
		config.map_seed = config.seed
		err = Session.start_match(config, m.id, m.text)
	elif args.has("join"):
		err = Session.join_online(args.join, names[0] if names.size() > 0 else "")
	elif args.has("online"):
		err = Session.start_match(config, config.map_id, "", [], [], [1], names)
		if err == "":
			print("HOSTING")
	elif not args.has("load") and not args.has("lesson"):
		err = Session.start_match(config, config.map_id, "", [], [], [], names)
	if err != "":
		_fail("start_match: " + err)
		_finish()
		return
	await _frames(5)
	var game = get_tree().current_scene
	game.hud.close_overlay()
	if not args.has("lesson"):
		game.begin_turn()
	await _frames(2)
	if args.has("pan"):
		game.camera.moved.emit(false)
		await _frames(1)
	for i in int(args.get("next", "0")):
		if game.director != null:
			game.director.next_line()
		elif game.script_dialog != null and game.script_dialog.waiting():
			# Continue, and no to questions (a yes to "explain that again?" repeats it).
			game.script_dialog.answer(game.script_dialog.buttons.get_child_count() == 1)
		await _frames(1)
	for turn in int(args.get("turns", "0")):
		await _wait_others(game)
		await _play_turn(game)
		if game.view.outcome != null:
			break
	if args.has("online") or args.has("join"):
		# The host waits for the client's last turn; the client stops at the host's next.
		if args.has("online"):
			await _wait_others(game)
		await _frames(5)
		var md5 := HashingContext.new()
		md5.start(HashingContext.HASH_MD5)
		md5.update(Session.engine.get_state_snapshot())
		print("STATE day %d %s" % [int(game.view.round), md5.finish().hex_encode()])
	if args.has("select"):
		_select(game, args.select)
		if args.has("build") and game.actions.has("builds"):
			for b in game.actions.builds:
				if b.options.size() > 1:
					game.choose_build(b)
					break
		if args.has("move"):
			var unit: int = game.selection.unit
			var start = game._view_unit(unit)
			game._do_move(game.actions.moves[-1])
			while game.busy:
				await _frames(1)
			if not game.actions.can_undo:
				_fail("the move cannot be undone")
			if args.has("undo"):
				game.undo_move()
				var back = game._view_unit(unit)
				if back.x != start.x or back.y != start.y or back.has_moved:
					_fail("undo left the unit at %s,%s" % [back.x, back.y])
			if args.has("confirm"):
				await _confirm_walking(game, unit)
	if args.has("results"):
		game.hud._lesson_results(args.results == "won")
		if args.has("retry"):
			game.retry_morning()
			await _frames(10)
			game = get_tree().current_scene
	if args.has("fire"):
		await _fire(game)
	if args.has("preview"):
		_preview(game)
	if args.has("library"):
		game.hud.show_library(args.library)
	if args.has("scores"):
		game.hud.show_scores()
	if args.has("keys"):
		await _keys(game, args["keys"].split(","))
	if args.has("focus"):
		var xy: PackedStringArray = args.focus.split(",")
		game.camera.bounds = Rect2()
		game.camera.focus(Vector2(int(xy[0]), int(xy[1])) * Art.TILE, true)
	if args.has("overview"):
		var world := Vector2(game.terrain.width, game.terrain.height) * Art.TILE
		var view: Vector2 = get_viewport().get_visible_rect().size - Vector2(0, 60)
		var fit := minf(view.x / world.x, view.y / world.y)
		game.camera.bounds = Rect2()
		game.camera.zoom = Vector2.ONE * fit
		game.camera.position = world / 2 + Vector2(0, -30) / fit
		game.hud.clear_side()
	await _frames(10)
	_finish()


## Presses each action for a few frames, through Godot's input pipeline (GUI first).
func _keys(game, keys: PackedStringArray) -> void:
	await _frames(5)
	for k in keys:
		var parts := k.split("*")
		for i in (int(parts[1]) if parts.size() > 1 else 1):
			for pressed in [true, false]:
				var e := InputEventAction.new()
				e.action = parts[0]
				e.pressed = pressed
				Input.parse_input_event(e)
				await _frames(3)
			await _settle(game)
		var f = get_viewport().gui_get_focus_owner()
		print("key %s → focus %s, overlay %s, selection %s, cursor %s" % [k,
			(f.text if "text" in f else f.name) if f else "none", game.hud.overlay != null,
			game.selection, game.board.cursor_tile if game.board.cursor_active else "off"])


## With `unit` just sent off: takes the move back, sends it again and confirms, never waiting for
## the walk, which must then play out at its own speed.
func _confirm_walking(game, unit: int) -> void:
	var node = game.board.unit_nodes[unit]
	if not node.moving:
		_fail("the unit is not walking")
	game.undo_move()
	var back = game._view_unit(unit)
	if node.moving or node.position != Vector2(back.x, back.y) * Art.TILE:
		_fail("undo left the unit walking")
	var m: Dictionary = game.actions.moves[-1]
	game._do_move(m)
	await _frames(3)
	game.confirm_unit()
	var u = game._view_unit(unit)
	var to := Vector2(u.x, u.y) * Art.TILE
	if not u.has_acted or not game.selection.is_empty():
		_fail("the move was not confirmed")
	if not node.moving or node.position == to:
		_fail("the walk did not carry on after Confirm")
	var start := Time.get_ticks_msec()
	while node.moving:
		await _frames(1)
	print("CONFIRM %d tiles, walked on for %d ms" % [m.path.size(), Time.get_ticks_msec() - start])
	if node.position != to:
		_fail("the walk ended at %s, not %s" % [node.position, to])


## Selects the viewer's first building that can fire (building attacks option); with
## --fire=shoot it also fires at the first target.
func _fire(game) -> void:
	for b in game.view.buildings:
		if int(b.owner) != game.viewer:
			continue
		var acts := Session.building_actions(int(b.id), game.viewer)
		if acts.get("fires", []).is_empty():
			continue
		game._select({"building": int(b.id)}, Vector2i(int(b.x), int(b.y)))
		game.camera.focus(Vector2(b.x, b.y) * Art.TILE, true)
		if args.fire == "shoot":
			game.confirm_fire(acts.fires[0])
			while game.busy:
				await _frames(1)
			game._select({"building": int(b.id)}, Vector2i(int(b.x), int(b.y)))
		return
	_fail("no building can fire")


func _preview(game) -> void:
	for u in game.view.units:
		if int(u.owner) != game.viewer:
			continue
		var acts := Session.unit_actions(int(u.id), game.viewer)
		if not acts.get("attacks", []).is_empty():
			game._select({"unit": int(u.id)}, Vector2i(int(u.x), int(u.y)))
			game.camera.focus(Vector2(u.x, u.y) * Art.TILE, true)
			game.hud.show_battle_preview(acts.info, acts.attacks[0])
			return
	_fail("no unit can attack")


func _select(game, kind: String) -> void:
	for u in game.view.units:
		if int(u.owner) == game.viewer and u.kind == kind:
			game._select({"unit": int(u.id)}, Vector2i(int(u.x), int(u.y)))
			game.camera.focus(Vector2(u.x, u.y) * Art.TILE, true)
			return
	for b in game.view.buildings:
		if int(b.owner) == game.viewer and b.kind == kind:
			game._select({"building": int(b.id)}, Vector2i(int(b.x), int(b.y)))
			game.camera.focus(Vector2(b.x, b.y) * Art.TILE, true)
			return
	_fail("nothing to select of kind " + kind)


## One turn through the UI's own paths: every unit attacks if it can, else moves; buildings
## train something affordable; then End Turn and Begin Turn for the next player.
func _play_turn(game) -> void:
	var me: int = game.viewer
	var ids := []
	for u in game.view.units:
		if int(u.owner) == me:
			ids.append(int(u.id))
	for id in ids:
		var u = game._view_unit(id)
		if u == null:
			continue
		game._select({"unit": id}, Vector2i(int(u.x), int(u.y)))
		var acts: Dictionary = game.actions
		if not acts.has("moves"):
			continue
		if not acts.attacks.is_empty() and not args.has("preview"):
			game.confirm_attack(acts.attacks[rng.randi() % acts.attacks.size()])
			await _settle(game)
		elif not acts.moves.is_empty():
			game._do_move(_toward_enemy(game, acts.moves))
			await _settle(game)
			if args.has("hurry") and not game.actions.get("attacks", []).is_empty():
				# Attack while still walking: the strike waits until the unit is there.
				var node = game.board.unit_nodes[id]
				var walking: bool = node.moving
				var to := Vector2(game._view_unit(id).x, game._view_unit(id).y) * Art.TILE
				game.confirm_attack(game.actions.attacks[0])
				if walking:
					await node.arrived
					if node.position != to:
						_fail("struck from %s, not %s" % [node.position, to])
					print("ATTACK after walking")
				await _settle(game)
		_check(game)
	for b in game.view.buildings.duplicate():
		if int(b.owner) != me:
			continue
		var acts := Session.building_actions(int(b.id), game.viewer)
		for t in acts.get("train", []):
			if t.error == null:
				if not game.submit_action(t):
					_fail("train refused: " + t.name)
				break
	game._clear_selection()
	game.end_turn()
	await _frames(2)
	# Online, the next turn's wait covers the other machine's.
	await _wait_others(game, false)
	if game.hud.overlay != null and game.view.outcome == null:
		game.hud.close_overlay()
		game.begin_turn()
	print("day %d, player %d to move" % [int(game.view.round), game.viewer + 1])
	_check(game)


## Waits out the AI's turn, or (online) the other machine's.
func _wait_others(game, remote := true) -> void:
	var until := Time.get_ticks_msec() + 120000
	while (game.ai_running or (remote and game.remote_running)) and Time.get_ticks_msec() < until:
		if game._ai_hold:
			_holds += 1
			print("AI hold %d" % _holds)
			if _holds == int(args.get("stop_at_hold", "0")):
				return
			game.ai_next()
		await _frames(1)
	if game.ai_running:
		_fail("the AI did not finish its turn")
	if remote and game.remote_running:
		_fail("the other machine did not finish its turn")


## The last seat becomes the AI, from --ai=DIFFICULTY[:PERSONALITY].
func _make_ai(config: Dictionary) -> void:
	var parts: PackedStringArray = args.ai.split(":")
	var seat: Dictionary = config.player_configs[-1]
	seat.is_ai = true
	seat.difficulty = parts[0] if parts[0] != "" else "Medium"
	seat.personality = parts[1] if parts.size() > 1 else "Ave"


## The move ending closest to a visible enemy unit; a random one if none is visible.
func _toward_enemy(game, moves: Array) -> Dictionary:
	var enemies: Array = game.view.units.filter(func(e): return int(e.owner) != game.viewer)
	if enemies.is_empty():
		return moves[rng.randi() % moves.size()]
	var best: Dictionary = moves[0]
	var best_d := 1 << 30
	for m in moves:
		for e in enemies:
			var d := absi(int(m.x) - int(e.x)) + absi(int(m.y) - int(e.y))
			if d < best_d:
				best_d = d
				best = m
	return best


## Waits until the move or battle animation is over (with --hurry, not for walks).
func _settle(game) -> void:
	await _frames(2)
	while game.busy or (game.board.walking() and not args.has("hurry")):
		await get_tree().process_frame


func _check(game) -> void:
	if game.view.is_empty() or not game.view.has("units"):
		_fail("empty view")


func _fail(msg: String) -> void:
	failures += 1
	printerr("AUTOPLAY FAILURE: ", msg)


func _finish() -> void:
	if args.has("shot"):
		get_viewport().get_texture().get_image().save_png(args.shot)
		print("saved ", args.shot)
	get_tree().quit(1 if failures > 0 else 0)
