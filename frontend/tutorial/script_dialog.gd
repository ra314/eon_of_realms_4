extends Node
## A mission script's dialogue (Design Docs/TUTORIAL.md): the original game's tutorial
## campaign talks through its own script in the engine (aok_engine::script). This shows the line
## the script is waiting on, with Continue, or Yes and No for a question, and sends the answer;
## the match waits until then. It also pans to what the script points the camera at and marks the
## tiles and units it highlights.

const Coach := preload("res://frontend/tutorial/coach.gd")

## Portraits by speaker: [unit kind, civ].
const PORTRAITS := {
	"Jean de Metz": ["KNIGHTS", "FRANKS"],
	"Earl Talbot": ["LONGSWORDSMEN", "BRITONS"],
	"Dauphin Charles": ["MILITIA", "FRANKS"],
}
const WIDTH := 620

var game: Node
var coach: Node2D
var panel: PanelContainer
var portrait: TextureRect
var speaker: Label
var text: Label
var buttons: HBoxContainer
var _camera_seq := -1
var _showing := ""
## The engine's turn passed while a line was open; the game carries on once it is answered.
var pass_deferred := false
var _sending := false


func _ready() -> void:
	coach = Coach.new()
	coach.hud = game.hud
	game.board.add_child(coach)
	_build()
	game.ui_event.connect(func(kind, _data):
		if kind == "refreshed":
			update())
	update()


func _build() -> void:
	# A full-screen catcher: while a line is open, the map takes no clicks.
	panel = PanelContainer.new()
	var style := Ui.panel_style()
	style.set_content_margin_all(14)
	style.bg_color.a = 0.97
	panel.add_theme_stylebox_override("panel", style)
	panel.set_anchors_preset(Control.PRESET_CENTER_BOTTOM)
	panel.offset_left = -WIDTH / 2.0
	panel.offset_right = WIDTH / 2.0
	panel.offset_bottom = -24
	panel.offset_top = -24
	panel.grow_vertical = Control.GROW_DIRECTION_BEGIN
	panel.mouse_filter = Control.MOUSE_FILTER_STOP
	var h := HBoxContainer.new()
	h.add_theme_constant_override("separation", 14)
	panel.add_child(h)
	portrait = TextureRect.new()
	portrait.custom_minimum_size = Vector2(80, 80)
	portrait.expand_mode = TextureRect.EXPAND_IGNORE_SIZE
	portrait.stretch_mode = TextureRect.STRETCH_KEEP_ASPECT_CENTERED
	portrait.size_flags_vertical = Control.SIZE_SHRINK_BEGIN
	h.add_child(portrait)
	var v := VBoxContainer.new()
	v.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	v.add_theme_constant_override("separation", 6)
	h.add_child(v)
	speaker = Ui.label("", 15)
	speaker.add_theme_color_override("font_color", Ui.PANEL_BORDER)
	v.add_child(speaker)
	text = Ui.label("", 18)
	text.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	text.custom_minimum_size = Vector2(WIDTH - 130, 0)
	v.add_child(text)
	buttons = HBoxContainer.new()
	buttons.alignment = BoxContainer.ALIGNMENT_END
	buttons.add_theme_constant_override("separation", 8)
	v.add_child(buttons)
	panel.visible = false
	game.hud.add_child(panel)


## Brings the panel, camera and marks up to date with the view.
func update() -> void:
	var m = game.view.get("mission")
	var s = m.get("script") if m is Dictionary else null
	if not s is Dictionary:
		panel.visible = false
		return
	if int(s.camera_seq) != _camera_seq:
		_camera_seq = int(s.camera_seq)
		refocus()
	var tiles: Array = s.marked_tiles.duplicate()
	for u in game.view.units:
		if s.marked_units.has(int(u.id)):
			tiles.append([u.x, u.y])
	coach.set_marks(tiles, [])
	var d = s.dialog
	if d == null or game.view.outcome != null:
		panel.visible = false
		_showing = ""
		return
	var key := "%s|%s|%s" % [d.speaker, d.text, d.ask]
	panel.visible = true
	if key == _showing:
		return
	_showing = key
	speaker.text = d.speaker
	text.text = d.text
	var look: Array = PORTRAITS.get(d.speaker, ["JOAN_OF_ARC", "FRANKS"])
	portrait.texture = Art.unit_texture(look[0], look[1])
	for c in buttons.get_children():
		c.queue_free()
	if d.ask:
		var yes := Ui.button("  Yes  ")
		yes.pressed.connect(answer.bind(true))
		buttons.add_child(yes)
		var no := Ui.button("  No  ")
		no.pressed.connect(answer.bind(false))
		buttons.add_child(no)
		yes.grab_focus.call_deferred()
	else:
		var next := Ui.button("  Continue ▸  ")
		next.pressed.connect(answer.bind(true))
		buttons.add_child(next)
		next.grab_focus.call_deferred()


## Points the camera where the script last did; false if it has not.
func refocus() -> bool:
	var s = game.view.mission.get("script")
	if not s is Dictionary or s.camera.is_empty():
		return false
	game.camera.focus(_centre(s.camera) * Art.TILE)
	return true


func _centre(tiles: Array) -> Vector2:
	var sum := Vector2.ZERO
	for t in tiles:
		sum += Vector2(float(t[0]) + 0.5, float(t[1]) + 0.5)
	return sum / tiles.size()


## Whether the script is waiting on the player.
func waiting() -> bool:
	return panel.visible


## Sends the answer; the game then carries on with whatever turn it was.
func answer(yes: bool) -> void:
	if _sending or not panel.visible:
		return
	_sending = true
	var r := Session.submit({"ScriptReply": {"yes": yes}})
	_sending = false
	if not r.ok:
		game.hud.show_toast(str(r.error), true)
		return
	_showing = ""
	game.after_dialog(r.events)


func _unhandled_input(event: InputEvent) -> void:
	if not panel.visible or game.hud.overlay != null:
		return
	var ask := buttons.get_child_count() == 2
	if event is InputEventKey and event.pressed and not event.echo:
		match event.keycode:
			KEY_SPACE, KEY_ENTER, KEY_KP_ENTER:
				if not ask:
					answer(true)
					get_viewport().set_input_as_handled()
			KEY_Y:
				if ask:
					answer(true)
					get_viewport().set_input_as_handled()
			KEY_N:
				if ask:
					answer(false)
					get_viewport().set_input_as_handled()


## The start of the player's day: kept for "Retry from this morning".
func snapshot_morning() -> void:
	if game.view.outcome != null or int(game.view.active_player) != game.viewer:
		return
	Session.morning = {"save": Session.engine.save_match(), "director": {}}
