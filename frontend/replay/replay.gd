extends Node
## The replay viewer (REQUIREMENTS.md §16.7): a saved match from above, with nothing hidden.
## Plays its commands one by one at a chosen speed, steps and jumps by command or by turn,
## scrubs with the slider, and can leave for a live match from the point shown.
##
## Keys: Space play / pause; Left / Right one command; Up / Down (or Page Up / Page Down) one
## turn; Home / End the start / the end; F follow the action; Escape the menu. The camera pans
## with WASD or a right / middle drag and zooms with the wheel, as in a match.
##
## Dev: `-- --replay=PATH [--replay-at=N] [--shot=out.png]` opens PATH at command N and saves a
## screenshot.

const TerrainLayer := preload("res://frontend/game/terrain_layer.gd")
const Board := preload("res://frontend/game/board.gd")
const CameraRig := preload("res://frontend/game/camera.gd")
const T := Art.TILE
## Commands per second for each speed choice; 0 = one whole turn per second.
const SPEEDS := [[1.0, "1 / s"], [3.0, "3 / s"], [8.0, "8 / s"], [20.0, "20 / s"], [60.0, "60 / s"], [0.0, "1 turn / s"]]
const LAST_COLOR := Color("ffd84a")
const LOG_LINES := 14

var board: Node2D
var camera: Camera2D
var view: Dictionary = {}
var length := 0
## [{entry, round, player}]: where each turn begins.
var turns: Array = []
var playing := false
var speed := 2
var follow := true
var _clock := 0.0
## The commands shown in the log: [player, text], the last at the end.
var _log: Array = []

var top_day: Label
var player_rows: Array = []
var slider: HSlider
var _slider_quiet := false
var position_label: Label
var last_label: Label
var log_label: RichTextLabel
var play_button: Button
var follow_box: CheckBox


func _ready() -> void:
	Audio.play_menu()
	var r: Dictionary = Session.replay
	length = int(r.length)
	turns = r.turns
	var terrain: Dictionary = JSON.parse_string(Session.engine.replay_terrain())
	var world := Node2D.new()
	add_child(world)
	var terrain_layer := TerrainLayer.new()
	world.add_child(terrain_layer)
	board = Board.new()
	world.add_child(board)
	camera = CameraRig.new()
	world.add_child(camera)
	terrain_layer.build(terrain)
	camera.bounds = Rect2(Vector2.ZERO, Vector2(terrain.width, terrain.height) * T)
	camera.zoom = Vector2.ONE * 0.6
	camera.focus(camera.bounds.get_center())
	RenderingServer.set_default_clear_color(Color(0.05, 0.05, 0.05))
	_build_ui()
	var at := 0
	var shot := ""
	for a in OS.get_cmdline_user_args():
		if a.begins_with("--replay-at="):
			at = int(a.trim_prefix("--replay-at="))
		elif a.begins_with("--shot="):
			shot = a.trim_prefix("--shot=")
	seek(at)
	if shot != "":
		_shoot.call_deferred(shot)


func _shoot(path: String) -> void:
	for i in 3:
		await get_tree().process_frame
	get_viewport().get_texture().get_image().save_png(path)
	print("saved ", path)
	get_tree().quit()


# --- Moving through the log ------------------------------------------------------------------

func cursor() -> int:
	return int(view.replay.cursor) if not view.is_empty() else 0


## Shows the match after its first `n` commands.
func seek(n: int) -> void:
	n = clampi(n, 0, length)
	var before := cursor() if not view.is_empty() else -1
	Session.engine.replay_seek(n)
	view = JSON.parse_string(Session.engine.replay_view())
	if n == before + 1 and view.replay.last != null:
		_log.append([int(view.replay.last_player), str(view.replay.last)])
		if _log.size() > LOG_LINES:
			_log.pop_front()
	elif n != before:
		_rebuild_log(n)
	_show()


## After a jump: the log is the few commands before the new point.
func _rebuild_log(n: int) -> void:
	_log = []
	var from := maxi(n - LOG_LINES, 0)
	if from >= n:
		return
	Session.engine.replay_seek(from)
	for i in range(from + 1, n + 1):
		Session.engine.replay_seek(i)
		var v: Dictionary = JSON.parse_string(Session.engine.replay_view())
		if v.replay.last != null:
			_log.append([int(v.replay.last_player), str(v.replay.last)])
	view = JSON.parse_string(Session.engine.replay_view())


## The index in `turns` of the turn the shown point belongs to.
func _turn_index() -> int:
	var c := cursor()
	var k := 0
	for i in turns.size():
		if int(turns[i].entry) <= c:
			k = i
	return k


func step(d: int) -> void:
	playing = false
	seek(cursor() + d)


func turn_step(d: int) -> void:
	playing = false
	var k := _turn_index()
	var start := int(turns[k].entry) if not turns.is_empty() else 0
	if d < 0:
		# Back to this turn's start, or the turn before when already there.
		if cursor() > start:
			seek(start)
		elif k > 0:
			seek(int(turns[k - 1].entry))
	elif k + 1 < turns.size():
		seek(int(turns[k + 1].entry))
	else:
		seek(length)


func toggle_play() -> void:
	if cursor() >= length:
		seek(0)
	playing = not playing
	_clock = 0.0
	_show_controls()


func _process(delta: float) -> void:
	if not playing:
		return
	var rate: float = SPEEDS[speed][0]
	_clock += delta
	if rate == 0.0:
		if _clock >= 1.0:
			_clock = 0.0
			var k := _turn_index()
			seek(int(turns[k + 1].entry) if k + 1 < turns.size() else length)
	else:
		var n := int(_clock * rate)
		if n > 0:
			_clock -= n / rate
			# Fast speeds take several commands per frame; only the last is drawn.
			for i in n - 1:
				if cursor() + 1 < length:
					Session.engine.replay_seek(cursor() + 1)
					var v: Dictionary = JSON.parse_string(Session.engine.replay_view())
					_log.append([int(v.replay.last_player), str(v.replay.last)])
					view = v
			seek(cursor() + 1)
			if _log.size() > LOG_LINES:
				_log = _log.slice(_log.size() - LOG_LINES)
	if cursor() >= length:
		playing = false
		_show_controls()


func _unhandled_input(event: InputEvent) -> void:
	if not (event is InputEventKey and event.pressed):
		return
	var handled := true
	match event.keycode:
		KEY_SPACE:
			toggle_play()
		KEY_LEFT:
			step(-1)
		KEY_RIGHT:
			step(1)
		KEY_UP, KEY_PAGEUP:
			turn_step(-1)
		KEY_DOWN, KEY_PAGEDOWN:
			turn_step(1)
		KEY_HOME:
			playing = false
			seek(0)
		KEY_END:
			playing = false
			seek(length)
		KEY_F:
			follow_box.button_pressed = not follow_box.button_pressed
		KEY_ESCAPE:
			Session.goto_menu()
		_:
			handled = false
	if handled:
		get_viewport().set_input_as_handled()


# --- Drawing ---------------------------------------------------------------------------------

func _show() -> void:
	board.update_view(view)
	var hl := {}
	var tiles: Array = view.replay.last_tiles
	for t in tiles:
		hl[Board.key(t[0], t[1])] = LAST_COLOR
	board.set_highlights(hl)
	if follow and not tiles.is_empty():
		var t = tiles[tiles.size() - 1]
		camera.keep_in_view(Vector2(int(t[0]) + 0.5, int(t[1]) + 0.5) * T, 0.6)
	_show_top()
	_show_controls()


func _seat_name(p: int) -> String:
	var who: String = Session.replay.seats.get(p, "")
	var pl: Dictionary = view.players[p]
	if who == "":
		who = "AI" if pl.is_ai else "Human"
	return "%s · %s · %s" % [_name(p), pl.civ_name, who]


## Player `p`'s nickname from the save, or "Player N".
func _name(p: int) -> String:
	return Session.display_name(p, Session.replay.get("names", []))


func _show_top() -> void:
	var active := int(view.active_player)
	var day := "Day %d" % int(view.round)
	if view.outcome != null:
		day += " · %s wins" % _name(int(view.outcome.winner))
	else:
		day += " · %s to play" % _name(active)
	top_day.text = day
	for i in player_rows.size():
		var row: Dictionary = player_rows[i]
		if i >= view.players.size():
			row.box.visible = false
			continue
		var p: Dictionary = view.players[i]
		row.name.text = ("▶ " if i == active and view.outcome == null else "   ") + _seat_name(i)
		row.name.add_theme_color_override("font_color", Art.player_color(i).lightened(0.35))
		var inc: Dictionary = p.income if p.income else {"food": 0, "gold": 0}
		row.age.text = Ui.age_name(p.age)
		row.food.text = "%d (+%d)" % [int(p.food), int(inc.food)]
		row.gold.text = "%d (+%d)" % [int(p.gold), int(inc.gold)]
		var units := 0
		var buildings := 0
		for u in view.units:
			if int(u.owner) == i:
				units += 1
		for b in view.buildings:
			if int(b.owner) == i:
				buildings += 1
		row.units.text = "Units %d / %d · Buildings %d" % [units, int(p.unit_cap), buildings]
		var sc = p.score
		row.score.text = "Score %d" % int(sc.total) if sc is Dictionary else ""
		if p.defeated:
			row.units.text += " · defeated"


func _show_controls() -> void:
	var c := cursor()
	_slider_quiet = true
	slider.max_value = length
	slider.value = c
	_slider_quiet = false
	var k := _turn_index() + 1
	position_label.text = "Command %d / %d · Turn %d / %d" % [c, length, k, turns.size()]
	play_button.text = "Pause" if playing else "Play"
	if view.replay.last != null:
		var p := int(view.replay.last_player)
		last_label.text = "P%d: %s" % [p + 1, view.replay.last]
		last_label.add_theme_color_override("font_color", Art.player_color(p).lightened(0.45))
	else:
		last_label.text = "The match begins."
		last_label.remove_theme_color_override("font_color")
	if c >= length and Session.replay.get("stopped") != null:
		last_label.text = "The replay ends here: " + _stopped_text()
		last_label.add_theme_color_override("font_color", Color("ff9a5b"))
	var lines := PackedStringArray()
	for e in _log:
		var col := Art.player_color(int(e[0])).lightened(0.45).to_html(false)
		lines.append("[color=#%s]P%d[/color] %s" % [col, int(e[0]) + 1, e[1]])
	# The messages of the shown day: ruins, battles, research, deaths.
	var msgs := PackedStringArray()
	var seen := {}
	for m in view.messages:
		var key := "%s|%s" % [m.get("player", -1), m.text]
		if int(m.round) == int(view.round) and not seen.has(key):
			seen[key] = true
			var to := "To P%d: " % (int(m.player) + 1) if m.has("player") else ""
			msgs.append("[color=#c8a060]%s%s[/color]" % [to, m.text])
	var text := "\n".join(lines)
	if not msgs.is_empty():
		text += "\n\n[b]Day %d[/b]\n" % int(view.round) + "\n".join(msgs.slice(maxi(msgs.size() - 8, 0)))
	log_label.text = text


## Why a replay of an older save stops before its end.
func _stopped_text() -> String:
	var st: Dictionary = Session.replay.stopped
	return "command %d of %d no longer plays under the current rules (%s)" % [
		int(st.entry) + 1, int(Session.replay.saved), st.error]


# --- Interface -------------------------------------------------------------------------------

func _build_ui() -> void:
	var ui := CanvasLayer.new()
	add_child(ui)

	var top := PanelContainer.new()
	var style := Ui.panel_style()
	style.set_content_margin_all(8)
	style.set_corner_radius_all(0)
	top.add_theme_stylebox_override("panel", style)
	top.set_anchors_preset(Control.PRESET_TOP_WIDE)
	ui.add_child(top)
	var tv := VBoxContainer.new()
	top.add_child(tv)
	var head := HBoxContainer.new()
	head.add_theme_constant_override("separation", 18)
	tv.add_child(head)
	head.add_child(Ui.heading("Replay"))
	var name_label := Ui.label(str(Session.replay.name), 16)
	name_label.add_theme_color_override("font_color", Ui.TEXT_DIM)
	head.add_child(name_label)
	top_day = Ui.label("", 18)
	head.add_child(top_day)
	var stopped = Session.replay.get("stopped")
	if stopped != null:
		var warn := Ui.label("Ends early: %s" % _stopped_text(), 15)
		warn.add_theme_color_override("font_color", Color("ff9a5b"))
		warn.tooltip_text = "The save was made before a rule change: the rest of the match would no longer play out the same way."
		warn.mouse_filter = Control.MOUSE_FILTER_PASS
		head.add_child(warn)
	for i in 4:
		var h := HBoxContainer.new()
		h.add_theme_constant_override("separation", 18)
		tv.add_child(h)
		var row := {"box": h, "name": Ui.label("", 16), "age": Ui.label("", 16)}
		row.name.custom_minimum_size = Vector2(330, 0)
		h.add_child(row.name)
		h.add_child(row.age)
		var food := Ui.icon_label(Art.icon("Food_Income"), "", 16)
		row.food = food.get_child(1)
		h.add_child(food)
		var gold := Ui.icon_label(Art.icon("Gold_Income"), "", 16)
		row.gold = gold.get_child(1)
		h.add_child(gold)
		row.units = Ui.label("", 16)
		h.add_child(row.units)
		row.score = Ui.label("", 16)
		h.add_child(row.score)
		player_rows.append(row)

	var side := PanelContainer.new()
	side.add_theme_stylebox_override("panel", Ui.panel_style())
	side.set_anchors_preset(Control.PRESET_RIGHT_WIDE)
	side.offset_left = -420
	side.offset_right = -8
	side.offset_top = 150
	side.offset_bottom = -120
	ui.add_child(side)
	log_label = RichTextLabel.new()
	log_label.bbcode_enabled = true
	log_label.scroll_following = true
	log_label.add_theme_font_size_override("normal_font_size", 14)
	log_label.add_theme_font_size_override("bold_font_size", 14)
	side.add_child(log_label)

	var bottom := PanelContainer.new()
	bottom.add_theme_stylebox_override("panel", style)
	bottom.set_anchors_preset(Control.PRESET_BOTTOM_WIDE)
	bottom.grow_vertical = Control.GROW_DIRECTION_BEGIN
	ui.add_child(bottom)
	var bv := VBoxContainer.new()
	bottom.add_child(bv)
	last_label = Ui.label("", 17)
	last_label.text_overrun_behavior = TextServer.OVERRUN_TRIM_ELLIPSIS
	bv.add_child(last_label)
	slider = HSlider.new()
	slider.min_value = 0
	slider.step = 1
	slider.focus_mode = Control.FOCUS_NONE
	slider.value_changed.connect(func(v):
		if not _slider_quiet:
			playing = false
			seek(int(v)))
	bv.add_child(slider)
	var bar := HBoxContainer.new()
	bar.add_theme_constant_override("separation", 8)
	bv.add_child(bar)
	var add := func(text: String, tip: String, f: Callable) -> Button:
		var b := Ui.button(text)
		b.tooltip_text = tip
		b.focus_mode = Control.FOCUS_NONE
		b.pressed.connect(f)
		bar.add_child(b)
		return b
	add.call("|<", "The start (Home)", func(): playing = false; seek(0))
	add.call("<< Turn", "Back a turn (Up)", func(): turn_step(-1))
	add.call("< Step", "Back a command (Left)", func(): step(-1))
	play_button = add.call("Play", "Play / pause (Space)", toggle_play)
	play_button.custom_minimum_size.x = 90
	add.call("Step >", "Forward a command (Right)", func(): step(1))
	add.call("Turn >>", "Forward a turn (Down)", func(): turn_step(1))
	add.call(">|", "The end (End)", func(): playing = false; seek(length))
	var speed_option := OptionButton.new()
	speed_option.focus_mode = Control.FOCUS_NONE
	for s in SPEEDS:
		speed_option.add_item(s[1])
	speed_option.select(speed)
	speed_option.tooltip_text = "Playback speed: commands per second"
	speed_option.item_selected.connect(func(i): speed = i; _clock = 0.0)
	bar.add_child(speed_option)
	follow_box = CheckBox.new()
	follow_box.text = "Follow"
	follow_box.tooltip_text = "Keep the last command on screen (F)"
	follow_box.button_pressed = follow
	follow_box.focus_mode = Control.FOCUS_NONE
	follow_box.toggled.connect(func(on): follow = on)
	bar.add_child(follow_box)
	position_label = Ui.label("", 15)
	position_label.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	position_label.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	bar.add_child(position_label)
	add.call("Play from here", "Leave the replay and play the match on from this point", func():
		var err := Session.branch_replay()
		if err != "":
			last_label.text = err)
	add.call("Menu", "Back to the menu (Escape)", Session.goto_menu)
