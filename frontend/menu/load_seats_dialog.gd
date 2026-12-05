extends PopupPanel
## Load Game's seat picker: who plays each seat of a save from here on (a person at this screen,
## the AI, Claude, a trained checkpoint, or a person online), each seat starting as it was saved.
## A seat the match began with as the AI keeps that in its rules: its AI cheats stay with it, and
## the match still ends once none of the seats it began with as people are left.

const Menu := preload("res://frontend/menu/menu.gd")

var game: Dictionary
var save: Dictionary
var seats: Dictionary
var on_load: Callable
var rows: Array[HBoxContainer] = []


## The picker for `save` of `game` (entries of `Session.list_games`), with `seats` as
## `Session.saved_seats` read them. Load calls `on_load` with {claude, online, rl, control}.
static func make(game_: Dictionary, save_: Dictionary, seats_: Dictionary,
		on_load_: Callable) -> PopupPanel:
	var d: PopupPanel = load("res://frontend/menu/load_seats_dialog.gd").new()
	d.game = game_
	d.save = save_
	d.seats = seats_
	d.on_load = on_load_
	d._build()
	return d


func _build() -> void:
	var style := Ui.panel_style()
	style.bg_color.a = 1.0
	add_theme_stylebox_override("panel", style)
	var v := VBoxContainer.new()
	v.custom_minimum_size = Vector2(640, 0)
	v.add_theme_constant_override("separation", 10)
	v.add_child(Ui.heading("Load Game"))
	v.add_child(Ui.label("%s · %s" % [game.title, save.label]))
	var hint := Ui.label("Who plays each seat from here on. Each starts as it was saved.", 14)
	hint.modulate = Color(1, 1, 1, 0.7)
	v.add_child(hint)
	var players: Array = seats.players
	for i in players.size():
		var row := _row(i, players[i])
		rows.append(row)
		v.add_child(row)
	var note := Ui.label("A seat that began as the AI keeps its AI cheats in any hands.", 14)
	note.modulate = Color(1, 1, 1, 0.7)
	note.visible = players.any(func(p): return p.get("is_ai", false))
	v.add_child(note)
	var buttons := HBoxContainer.new()
	buttons.alignment = BoxContainer.ALIGNMENT_END
	buttons.add_theme_constant_override("separation", 10)
	var cancel := Ui.button("Cancel")
	cancel.custom_minimum_size.x = 120
	cancel.pressed.connect(hide)
	buttons.add_child(cancel)
	var go := Ui.button("Load")
	go.custom_minimum_size.x = 120
	go.pressed.connect(_on_load_pressed)
	buttons.add_child(go)
	v.add_child(buttons)
	add_child(v)
	popup_hide.connect(queue_free)
	(func(): if go.is_inside_tree(): go.grab_focus()).call_deferred()


## Seat `i`: its colour, name and civilization, who plays it and, for the AI, its personality.
func _row(i: int, pc: Dictionary) -> HBoxContainer:
	var row := HBoxContainer.new()
	row.add_theme_constant_override("separation", 8)
	var swatch := ColorRect.new()
	swatch.color = Art.player_color(i)
	swatch.custom_minimum_size = Vector2(24, 24)
	row.add_child(swatch)
	var who := Ui.label("%s · %s" % [Session.display_name(i, seats.get("names", [])),
		_civ_name(str(pc.get("civ", "")))])
	who.custom_minimum_size = Vector2(220, 0)
	who.clip_text = true
	row.add_child(who)
	var controller := OptionButton.new()
	for c in Menu.CONTROLLERS:
		controller.add_item(c[0])
	_add_rl_models(controller, i)
	Ui.drop_below(controller)
	row.add_child(controller)
	var personality := OptionButton.new()
	for p in Menu.PERSONALITIES:
		personality.add_item(p[0])
	Ui.drop_below(personality)
	row.add_child(personality)
	var ai: Variant = _saved_ai(i, pc)
	controller.select(_saved_controller(controller, i, ai))
	personality.select(maxi(0, Menu.PERSONALITIES.map(func(p): return p[1]).find(
		ai[0] if ai != null else "Ave")))
	var ai_only := func(_k := 0):
		personality.disabled = not _is_ai(controller.selected)
	controller.item_selected.connect(ai_only)
	ai_only.call()
	return row


## The scripted AI that played seat `i` when saved, [personality, difficulty], or null.
func _saved_ai(i: int, pc: Dictionary) -> Variant:
	for c in seats.get("control", []):
		if int(c.player) == i:
			return null if c.personality == null else [str(c.personality), str(c.difficulty)]
	return _match_ai(pc)


## The AI the match began with on a seat, [personality, difficulty], or null for a person.
func _match_ai(pc: Dictionary) -> Variant:
	if not pc.get("is_ai", false):
		return null
	var p = pc.get("personality")
	var d = pc.get("difficulty")
	return ["Ave" if p == null else str(p), "Medium" if d == null else str(d)]


## The item of `controller` that seat `i` was saved with.
func _saved_controller(controller: OptionButton, i: int, ai: Variant) -> int:
	for s in seats.get("rl", []):
		if int(s.player) == i:
			# The checkpoint's item, if it is still offered for this seat.
			for k in range(Menu.CONTROLLERS.size(), controller.item_count):
				if int(controller.get_item_metadata(k)) == int(s.model):
					return k
			return 0
	if seats.get("claude", []).has(i):
		return Menu.CLAUDE
	if seats.get("online", []).has(i):
		return Menu.ONLINE
	if ai == null:
		return 0
	for k in Menu.CONTROLLERS.size():
		if _is_ai(k) and Menu.CONTROLLERS[k][1] == ai[1]:
			return k
	return Menu.AI_MEDIUM


## The trained checkpoints for this map and seat after CONTROLLERS, as on the new-game menu;
## each item's metadata is its index in `Session.rl_models`.
func _add_rl_models(controller: OptionButton, seat: int) -> void:
	if game.map == "":
		return
	for m in Session.rl_models_for(game.map, seat, seats.players.size()):
		controller.add_item(Session.rl_label(m))
		controller.set_item_metadata(controller.item_count - 1, m)


## Whether controller item `k` is the scripted AI.
func _is_ai(k: int) -> bool:
	return Menu.is_ai(k)


func _civ_name(id: String) -> String:
	for c in Session.catalog.get("civs", []):
		if c.id == id:
			return str(c.name)
	return Ui.pretty(id)


func _on_load_pressed() -> void:
	var chosen := {"claude": [], "online": [], "rl": [], "control": []}
	for i in rows.size():
		var controller: OptionButton = rows[i].get_child(2)
		var personality: OptionButton = rows[i].get_child(3)
		var k := controller.selected
		var ai: Variant = null
		if _is_ai(k):
			ai = [Menu.PERSONALITIES[personality.selected][1], Menu.CONTROLLERS[k][1]]
		elif k == Menu.CLAUDE:
			chosen.claude.append(i)
		elif k == Menu.ONLINE:
			chosen.online.append(i)
		elif k >= Menu.CONTROLLERS.size():
			var m := int(controller.get_item_metadata(k))
			chosen.rl.append({"player": i, "model": m,
				"max_rounds": Session.rl_max_rounds(m, game.map)})
		# Only the seats played otherwise than the match began.
		if ai != _match_ai(seats.players[i]):
			chosen.control.append({"player": i, "personality": null if ai == null else ai[0],
				"difficulty": null if ai == null else ai[1]})
	var load_it := on_load
	hide()
	load_it.call(chosen)
