extends CanvasLayer
## The match HUD: resource bar, selection panel with the selected unit's or building's actions,
## message log, battle preview, hotseat hand-off, scoreboard, results and the game menu. Every
## button sends an engine-supplied command back through `game`.

const ScoreGraph := preload("res://frontend/game/score_graph.gd")
const FocusTip := preload("res://frontend/game/focus_tip.gd")
const SCORE_COLUMNS := ["Total", "Military", "Economy", "Research", "Exploration"]

var game: Node

var top_player: Label
var top_day: Label
var top_age: Label
var top_food: Label
var top_gold: Label
var top_units: Label
var top_research: Label
var top_rl_badge: Label
var cancel_button: Button
var age_button: Button
var trade_button: MenuButton
var end_turn_button: Button
var next_unit_button: Button

var side: PanelContainer
var side_box: VBoxContainer
var log_label: RichTextLabel
var toast: Label
## Who is playing when it is not a person here: a Claude seat waiting or thinking.
var status: Label
## What a Claude seat says to the other players.
var speech: Label
var speech_tween: Tween
var overlay: Control
## Whether Circle / Esc closes the open overlay (not the hand-off or results screens).
var overlay_closable := false
## The action that opened the overlay and closes it again ("" for none).
var overlay_toggle := ""
## The side panel's buttons have the keyboard / controller focus: kept on the same button when
## the panel is rebuilt after an action.
var side_focus_wanted := false
var _side_focus_index := 0
## HUD controls by id, for the tutorial's coach marks: "end_turn", "age_up", "trade", "food",
## "gold", "units", "research", "log", "side", "objectives", …
var controls := {}
## A mission's objectives (TUTORIAL.md §3): the lesson title, the advisor's current task and
## each objective, ticked when met.
var objectives_panel: PanelContainer
var objectives_box: VBoxContainer
var task_label: Label
var objectives_open := true
var _last_mission = null
## While a computer player has its turn: its playback speed, and in Step mode Next.
var ai_bar: PanelContainer
var ai_speed_option: OptionButton
var ai_next_button: Button
var ai_finish_button: Button
## How far an AI that looks ahead has got with it.
var ai_progress: HBoxContainer
var ai_progress_label: Label
var ai_progress_bar: ProgressBar


func _ready() -> void:
	_build_top_bar()
	_build_side_panel()
	_build_log()
	_build_objectives()
	toast = Label.new()
	toast.set_anchors_preset(Control.PRESET_CENTER_TOP)
	toast.position.y = 64
	toast.add_theme_font_size_override("font_size", 18)
	toast.add_theme_color_override("font_outline_color", Color.BLACK)
	toast.add_theme_constant_override("outline_size", 6)
	toast.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	toast.grow_horizontal = Control.GROW_DIRECTION_BOTH
	add_child(toast)
	status = _banner(96, Color("9ec9ff"))
	speech = _banner(126, Color("ffe7a0"))
	_build_ai_bar()
	add_child(FocusTip.new())


## Top right, below the top bar, while a computer player has its turn: how fast it plays, and
## in Step mode Next (Space / Enter) for its next move or attack. Finish Turn plays the rest of
## its turn at once.
func _build_ai_bar() -> void:
	ai_bar = PanelContainer.new()
	ai_bar.add_theme_stylebox_override("panel", Ui.panel_style())
	ai_bar.anchor_left = 1.0
	ai_bar.anchor_right = 1.0
	ai_bar.offset_right = -12
	ai_bar.offset_left = -12
	ai_bar.offset_top = 76
	ai_bar.grow_horizontal = Control.GROW_DIRECTION_BEGIN
	ai_bar.visible = false
	add_child(ai_bar)
	var v := VBoxContainer.new()
	v.add_theme_constant_override("separation", 8)
	ai_bar.add_child(v)
	var h := HBoxContainer.new()
	h.add_theme_constant_override("separation", 10)
	h.alignment = BoxContainer.ALIGNMENT_END
	v.add_child(h)
	ai_progress = HBoxContainer.new()
	ai_progress.add_theme_constant_override("separation", 10)
	ai_progress.visible = false
	v.add_child(ai_progress)
	ai_progress_label = Ui.label("Looking ahead", 16)
	ai_progress.add_child(ai_progress_label)
	ai_progress_bar = ProgressBar.new()
	ai_progress_bar.custom_minimum_size = Vector2(180, 22)
	ai_progress_bar.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	ai_progress_bar.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	ai_progress.add_child(ai_progress_bar)
	h.add_child(Ui.label("AI animation speed", 16))
	ai_speed_option = Session.ai_speed_option()
	ai_speed_option.focus_mode = Control.FOCUS_NONE
	ai_speed_option.item_selected.connect(func(_i): game.ai_speed_changed())
	h.add_child(ai_speed_option)
	ai_next_button = Ui.button("Next ▸")
	ai_next_button.focus_mode = Control.FOCUS_NONE
	ai_next_button.tooltip_text = "Play the computer player's next move or attack (Space / Enter)"
	ai_next_button.pressed.connect(func(): game.ai_next())
	h.add_child(ai_next_button)
	ai_finish_button = Ui.button("Finish Turn")
	ai_finish_button.focus_mode = Control.FOCUS_NONE
	ai_finish_button.tooltip_text = "Play the rest of the computer player's turn at once"
	ai_finish_button.pressed.connect(func(): game.ai_finish())
	h.add_child(ai_finish_button)


## `progress`: how far (0 to 1) the AI has got with looking ahead, or null while it is not.
func set_ai_progress(progress) -> void:
	update_rl_badge()
	ai_progress.visible = progress != null
	if progress != null:
		var badge := Session.rl_badge()
		ai_progress_label.text = String(badge.get("progress_text", "Looking ahead"))
		ai_progress_bar.value = float(progress) * 100.0


## Refreshes the compact RL backend badge in the top bar ("RL K=24 · GPU" / "RL K=4 · CPU").
func update_rl_badge() -> void:
	if top_rl_badge == null:
		return
	var badge := Session.rl_badge()
	top_rl_badge.visible = not badge.is_empty()
	if badge.is_empty():
		return
	top_rl_badge.text = String(badge.text)
	top_rl_badge.tooltip_text = String(badge.tooltip)
	top_rl_badge.add_theme_color_override(
		"font_color",
		Color("7ee787") if bool(badge.is_gpu) else Color("ffd27f")
	)


## Shows the AI bar (or hides it, `on` false); `waiting`: Step mode is waiting for Next.
func update_ai_bar(on: bool, waiting := false, finishing := false) -> void:
	ai_bar.visible = on
	if not on:
		set_ai_progress(null)
		return
	var speed := Session.ai_speed()
	ai_speed_option.select(speed)
	var step: bool = Session.AI_SPEEDS[speed][1] < 0.0
	ai_next_button.visible = step and not finishing
	ai_next_button.disabled = not waiting
	ai_finish_button.visible = speed != 0 and not finishing


## A centred line of text below the top bar.
func _banner(y: float, color: Color) -> Label:
	var l := Label.new()
	l.set_anchors_preset(Control.PRESET_CENTER_TOP)
	l.position.y = y
	l.add_theme_font_size_override("font_size", 18)
	l.add_theme_color_override("font_color", color)
	l.add_theme_color_override("font_outline_color", Color.BLACK)
	l.add_theme_constant_override("outline_size", 6)
	l.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	l.grow_horizontal = Control.GROW_DIRECTION_BOTH
	l.mouse_filter = Control.MOUSE_FILTER_IGNORE
	add_child(l)
	return l


## A line that stays until replaced; "" clears it.
func set_status(text: String) -> void:
	status.text = text


## Words for the other players, shown for a while.
func show_speech(text: String) -> void:
	if speech_tween:
		speech_tween.kill()
	speech.text = text
	speech.modulate.a = 1.0
	speech_tween = create_tween()
	speech_tween.tween_interval(8.0)
	speech_tween.tween_property(speech, "modulate:a", 0.0, 1.0)


# --- Top bar -------------------------------------------------------------------------------

func _build_top_bar() -> void:
	var bar := PanelContainer.new()
	var style := Ui.panel_style()
	style.set_content_margin_all(6)
	style.set_corner_radius_all(0)
	bar.add_theme_stylebox_override("panel", style)
	bar.set_anchors_preset(Control.PRESET_TOP_WIDE)
	add_child(bar)
	var h := HBoxContainer.new()
	h.add_theme_constant_override("separation", 18)
	bar.add_child(h)
	top_player = Ui.label("", 18)
	top_player.mouse_filter = Control.MOUSE_FILTER_PASS
	h.add_child(top_player)
	top_day = Ui.label("", 18)
	h.add_child(top_day)
	var age := Ui.icon_label(Art.tex("res://Assets/Icons/UI_Icon_Popup_Age.png"), "", 18)
	top_age = age.get_child(1)
	top_age.mouse_filter = Control.MOUSE_FILTER_PASS
	h.add_child(age)
	var food := Ui.icon_label(Art.icon("Food_Income"), "", 18)
	top_food = food.get_child(1)
	h.add_child(food)
	controls.food = food
	var gold := Ui.icon_label(Art.icon("Gold_Income"), "", 18)
	top_gold = gold.get_child(1)
	h.add_child(gold)
	controls.gold = gold
	top_units = Ui.label("", 18)
	h.add_child(top_units)
	controls.units = top_units
	top_research = Ui.label("", 16)
	controls.research = top_research
	top_research.add_theme_color_override("font_color", Ui.TEXT_DIM)
	h.add_child(top_research)
	cancel_button = Ui.button("Cancel")
	cancel_button.tooltip_text = "Cancel this turn's research or Age Up, with a full refund"
	cancel_button.pressed.connect(func(): game.submit_action(game.player_actions.cancel))
	h.add_child(cancel_button)

	var spacer := Control.new()
	spacer.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	h.add_child(spacer)
	top_rl_badge = Ui.label("", 15)
	top_rl_badge.mouse_filter = Control.MOUSE_FILTER_PASS
	top_rl_badge.visible = false
	h.add_child(top_rl_badge)
	var research := Ui.button("Research")
	research.tooltip_text = "Every technology your buildings offer (R / X)"
	research.pressed.connect(show_research)
	h.add_child(research)
	controls.research_menu = research
	var review := Ui.button("Empire")
	review.tooltip_text = "Empire Review: income, units, villagers and Town Centers (E / Y)"
	review.pressed.connect(show_empire_review)
	h.add_child(review)
	controls.empire_review = review

	trade_button = MenuButton.new()
	trade_button.text = "Trade"
	trade_button.flat = false
	trade_button.get_popup().id_pressed.connect(func(id):
		game.submit_action(game.player_actions.buy_food if id == 0 else game.player_actions.buy_gold))
	h.add_child(trade_button)
	controls.trade = trade_button
	age_button = Ui.button("Age Up")
	controls.age_up = age_button
	age_button.pressed.connect(func(): game.submit_action(game.player_actions.age_up))
	h.add_child(age_button)
	var scores := Ui.button("Scores")
	scores.tooltip_text = "Every player's score, and how it has changed day by day"
	scores.pressed.connect(show_scores)
	h.add_child(scores)
	controls.scores = scores
	var menu := Ui.button("Menu")
	menu.pressed.connect(show_game_menu)
	h.add_child(menu)
	next_unit_button = Ui.button("Next Unit")
	next_unit_button.tooltip_text = "Select the next unit that has not moved or acted (Tab / RB move the cursor to it)"
	next_unit_button.pressed.connect(func(): game.select_next_ready_unit())
	h.add_child(next_unit_button)
	controls.next_unit = next_unit_button
	end_turn_button = Ui.button("  End Turn  ")
	end_turn_button.tooltip_text = "End your turn (End or Shift+Enter / Start asks first)"
	end_turn_button.pressed.connect(request_end_turn)
	h.add_child(end_turn_button)
	controls.end_turn = end_turn_button
	# Clicked with the mouse, these must not keep the focus: the arrow keys would then move along
	# the bar instead of the map cursor. Every one has a key, or a place in Research / Empire.
	for c in h.get_children():
		if c is BaseButton:
			c.focus_mode = Control.FOCUS_NONE


## The hold-out rule in words, e.g. "Player 2 wins if still standing at the end of day 100."
static func hold_out_text(view: Dictionary) -> String:
	var hold: Dictionary = view.hold_out
	return "%s wins if still standing at the end of day %d." % [Session.display_name(int(hold.player)), int(hold.rounds)]


func update_top(view: Dictionary, actions: Dictionary) -> void:
	var me: Dictionary = view.players[int(view.viewer)]
	top_player.text = "%s — %s" % [Session.display_name(int(me.id)), me.civ_name]
	top_player.add_theme_color_override("font_color", Art.player_color(int(me.id)).lightened(0.3))
	top_player.tooltip_text = LibraryView.wrap_text(LibraryView.civ_bonuses(me.civ))
	top_day.text = "Day %d" % int(view.round)
	top_day.tooltip_text = ""
	var hold = view.get("hold_out")
	if hold != null:
		# Hannibal's Crossing (REQUIREMENTS.md §13.6): the camp wins by holding out.
		top_day.text = "Day %d of %d" % [int(view.round), int(hold.rounds)]
		top_day.tooltip_text = hold_out_text(view)
	top_age.text = "%s  (%d techs)" % [Ui.age_name(me.age), int(me.techs_this_age)]
	top_age.tooltip_text = LibraryView.wrap_text(LibraryView.age_quote(me.age))
	var inc: Dictionary = me.income if me.income else {"food": 0, "gold": 0}
	top_food.text = "%d  (+%d)" % [int(me.food), int(inc.food)]
	top_gold.text = "%d  (+%d)" % [int(me.gold), int(inc.gold)]
	top_units.text = "Units %d / %d" % [int(me.unit_count), int(me.unit_cap)]
	top_research.text = ("Researching: " + me.pending.name) if me.pending else ""
	update_rl_badge()
	cancel_button.visible = actions.cancel.error == null
	var my_turn := int(view.active_player) == int(view.viewer) and view.outcome == null
	end_turn_button.disabled = not my_turn
	next_unit_button.disabled = not my_turn or not view.units.any(func(u):
		return int(u.owner) == int(view.viewer) and not u.has_moved and not u.has_acted and not u.newly_trained)
	var age_up: Dictionary = actions.age_up
	age_button.disabled = age_up.error != null or not my_turn
	var req = actions.age_up_techs_required
	if age_up.cost:
		age_button.tooltip_text = "Advance to %s: %s" % [_next_age(me.age), Ui.cost_text(age_up.cost)]
	elif req != null:
		age_button.tooltip_text = str(age_up.error)
	else:
		age_button.tooltip_text = "Already in %s, the last age" % Ui.age_name("Imperial")
	if age_up.error != null and age_up.cost:
		age_button.tooltip_text += "\n" + str(age_up.error)
	var p := trade_button.get_popup()
	p.clear()
	var give := int(actions.trade_give)
	var get := int(actions.trade_receive)
	p.add_item("Buy %d food for %d gold" % [get, give], 0)
	p.set_item_disabled(0, actions.buy_food.error != null)
	p.add_item("Buy %d gold for %d food" % [get, give], 1)
	p.set_item_disabled(1, actions.buy_gold.error != null)
	trade_button.disabled = not my_turn


# --- Selection panel -----------------------------------------------------------------------

func _build_side_panel() -> void:
	side = PanelContainer.new()
	side.add_theme_stylebox_override("panel", Ui.panel_style())
	side.set_anchors_preset(Control.PRESET_RIGHT_WIDE)
	side.offset_left = -360
	side.offset_top = 56
	side.offset_bottom = -8
	side.offset_right = -8
	add_child(side)
	var scroll := ScrollContainer.new()
	scroll.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	scroll.follow_focus = true
	side.add_child(scroll)
	side_box = VBoxContainer.new()
	side_box.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	side_box.add_theme_constant_override("separation", 6)
	scroll.add_child(side_box)
	side.visible = false
	controls.side = side


func clear_side() -> void:
	for c in side_box.get_children():
		c.queue_free()
	side.visible = false
	side_focus_wanted = false


## Enter / A on the selection: the keyboard / controller moves to the side panel's buttons.
## False when it has none to press.
func focus_side() -> bool:
	var bs := Controls.buttons(side_box)
	if not side.visible or bs.is_empty():
		return false
	# Start on the first action that can be taken (Build, Train, a hero power, …); only when there
	# is none, on Confirm / Undo Move. Never on a Library link.
	var first := bs.find_custom(func(b): return not b.has_meta("library") and not b.has_meta("fallback"))
	if first < 0:
		first = bs.find_custom(func(b): return not b.has_meta("library"))
	side_focus_wanted = true
	_side_focus_index = maxi(first, 0)
	bs[_side_focus_index].grab_focus()
	return true


## After the panel is rebuilt (an action redraws it) or an overlay over it closes: focus the
## button where the focus was, if the panel still has the focus.
func _refocus_side() -> void:
	if not side_focus_wanted or overlay != null:
		return
	var bs := Controls.buttons(side_box)
	if not side.visible or bs.is_empty():
		side_focus_wanted = false
		return
	bs[clampi(_side_focus_index, 0, bs.size() - 1)].grab_focus()


func _side_header(tex: Texture2D, title: String, owner: int, subtitle: String) -> void:
	var f := get_viewport().gui_get_focus_owner()
	if f != null and side_box.is_ancestor_of(f):
		_side_focus_index = maxi(0, Controls.buttons(side_box).find(f))
	if side_focus_wanted:
		_refocus_side.call_deferred()
	(func(): Controls.link_rows(side_box)).call_deferred()
	for c in side_box.get_children():
		c.queue_free()
	side.visible = true
	var h := HBoxContainer.new()
	var pic := TextureRect.new()
	pic.texture = tex
	pic.custom_minimum_size = Vector2(88, 88)
	pic.expand_mode = TextureRect.EXPAND_IGNORE_SIZE
	pic.stretch_mode = TextureRect.STRETCH_KEEP_ASPECT_CENTERED
	h.add_child(pic)
	var v := VBoxContainer.new()
	var t := Ui.heading(title)
	t.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	t.custom_minimum_size = Vector2(220, 0)
	v.add_child(t)
	if owner >= 0:
		var o := Ui.label(game.player_name(owner), 14)
		o.add_theme_color_override("font_color", Art.player_color(owner).lightened(0.3))
		v.add_child(o)
	if subtitle != "":
		var s := Ui.label(subtitle, 14)
		s.add_theme_color_override("font_color", Ui.TEXT_DIM)
		s.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		s.custom_minimum_size = Vector2(220, 0)
		v.add_child(s)
	h.add_child(v)
	side_box.add_child(h)


func _stats(pairs: Array) -> void:
	var g := GridContainer.new()
	g.columns = 3
	g.add_theme_constant_override("h_separation", 14)
	for p in pairs:
		var cell := Ui.icon_label(Art.icon(p[0]), str(p[1]), 16)
		# An optional third entry: hover text.
		if p.size() > 2 and p[2] != "":
			FocusTip.explain(cell, LibraryView.wrap_text(p[2]))
		g.add_child(cell)
	side_box.add_child(g)


func _section(title: String) -> void:
	var l := Ui.label(title, 15)
	l.add_theme_color_override("font_color", Ui.PANEL_BORDER)
	side_box.add_child(HSeparator.new())
	side_box.add_child(l)


## A button that submits `action`. With a library `page`, a "?" beside it opens that page.
func _action_button(text: String, action: Dictionary, tooltip := "", page := "") -> Button:
	var b := Ui.button(text)
	b.alignment = HORIZONTAL_ALIGNMENT_LEFT
	b.text_overrun_behavior = TextServer.OVERRUN_TRIM_ELLIPSIS
	var err = action.get("error")
	b.disabled = err != null
	b.tooltip_text = tooltip if err == null else (tooltip + ("\n\n" if tooltip != "" else "") + str(err))
	b.pressed.connect(func(): game.submit_action(action))
	if page == "":
		side_box.add_child(b)
		return b
	var row := HBoxContainer.new()
	b.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	row.add_child(b)
	row.add_child(_library_button("?", page))
	side_box.add_child(row)
	return b


func _library_button(text: String, page: String) -> Button:
	var b := Ui.button(text)
	b.custom_minimum_size.x = 36
	b.tooltip_text = "Read about it in the Great Library"
	b.set_meta("library", true)
	b.pressed.connect(show_library.bind(page))
	return b


## "Library: <title>" under the selection's stats, when it has a library page.
func _library_link(page: String) -> void:
	if page == "" or not LibraryView.pages().has(page):
		return
	var b := _library_button("Library: " + LibraryView.pages()[page].title, page)
	b.alignment = HORIZONTAL_ALIGNMENT_LEFT
	b.tooltip_text = LibraryView.page_excerpt(page)
	side_box.add_child(b)


## The unit's special abilities, each with its description as a tooltip.
func _abilities(ids: Array) -> void:
	var flow := HFlowContainer.new()
	flow.add_theme_constant_override("h_separation", 6)
	flow.add_child(Ui.label("Abilities:", 13))
	for id in ids:
		var l := Ui.label(LibraryView.ability_name(id), 13)
		l.add_theme_color_override("font_color", Ui.PANEL_BORDER)
		FocusTip.explain(l, LibraryView.wrap_text(LibraryView.ability_text(id)))
		flow.add_child(l)
	side_box.add_child(flow)


## The unit's veteran ribbons (REQUIREMENTS.md §7.7): earned and still to earn, with what they
## give and how far the next one is on hover.
func _ribbons(u: Dictionary) -> void:
	const MAX := 3
	var have := int(u.ribbons)
	var battles := int(u.get("battles", 0))
	var per := 2 if u.abilities.has("SEASONED_VETERAN") else 3
	var row := HBoxContainer.new()
	row.add_theme_constant_override("separation", 2)
	for i in MAX:
		var t := TextureRect.new()
		t.texture = Art.ribbon_texture()
		t.custom_minimum_size = Vector2(20, 28)
		t.expand_mode = TextureRect.EXPAND_IGNORE_SIZE
		t.stretch_mode = TextureRect.STRETCH_KEEP_ASPECT_CENTERED
		t.mouse_filter = Control.MOUSE_FILTER_IGNORE
		if i >= have:
			t.modulate = Color(1, 1, 1, 0.2)
		row.add_child(t)
	var l := Ui.label(" Veteran" if have > 0 else " Not yet a veteran", 13)
	l.add_theme_color_override("font_color", Ui.TEXT_DIM)
	l.mouse_filter = Control.MOUSE_FILTER_IGNORE
	row.add_child(l)
	var text := "Veteran ribbons: %d of %d. Each ribbon gives +15%% Attack and +15%% Defense" % [have, MAX]
	text += (" (now +%d%% each).\n\n" % (15 * have)) if have > 0 else ".\n\n"
	text += "A unit earns a ribbon for every %d battles it fights, attacking or defending%s. " % [
		per, " (Seasoned Veteran: 2 instead of 3)" if per == 2 else ""]
	if have >= MAX:
		text += "This unit has all three."
	else:
		var left := per * (have + 1) - battles
		text += "Battles fought: %d; the next ribbon after %d more." % [battles, left]
	FocusTip.explain(row, LibraryView.wrap_text(text))
	side_box.add_child(row)


func _hint(text: String) -> void:
	var l := Ui.label(text, 13)
	l.add_theme_color_override("font_color", Ui.TEXT_DIM)
	l.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	l.custom_minimum_size = Vector2(300, 0)
	side_box.add_child(l)


func show_unit(acts: Dictionary, terrain: String) -> void:
	var u: Dictionary = acts.info
	var state := ""
	if u.newly_trained:
		state = "Newly trained: ready next turn"
	elif u.has_acted:
		state = "Has acted this turn"
	elif u.has_moved:
		state = "Has moved this turn"
	_side_header(Art.unit_texture(u.kind, u.civ), u.name, int(u.owner), state)
	_stats([
		["Health", int(u.hp)], ["Attack", int(u.atk)], ["Defense", _stat_or_unknown(u.def)],
		["Range", int(u.range)], ["Speed", int(u.speed)], ["Sight", _stat_or_unknown(u.sight),
			"Sight: how far the unit sees. Each tile it looks into costs sight points by its terrain (forests, swamps and mountains block more), so the area is not a circle; hills and mountains under the unit add to it."
			+ ("\n\nThe dashed outline on the map marks the tiles it sees from here (only those you have explored)." if u.get("vision") is Array else "")],
	])
	if int(u.ribbons) > 0 or int(u.get("battles", 0)) > 0:
		_ribbons(u)
	var extra := PackedStringArray()
	extra.append(str(u.category) if terrain == "" else "%s on %s" % [str(u.category), game.pretty(terrain)])
	_hint(", ".join(extra))
	if not u.abilities.is_empty():
		_abilities(u.abilities)
	_library_link(LibraryView.unit_page(u.kind))
	if not acts.has("moves"):
		return
	var stay = acts.get("stay")
	if acts.confirm != null or stay != null or acts.can_undo:
		var row := HBoxContainer.new()
		if acts.confirm != null:
			var ok := Ui.button("Confirm")
			ok.tooltip_text = "Keep this move and end the unit's turn (also happens when you select something else)"
			ok.size_flags_horizontal = Control.SIZE_EXPAND_FILL
			ok.pressed.connect(func(): game.confirm_unit())
			ok.set_meta("fallback", true)
			row.add_child(ok)
		elif stay != null:
			var ok := Ui.button("Confirm")
			ok.tooltip_text = "Stay on this tile and end the unit's turn (or click the unit's tile again)"
			ok.size_flags_horizontal = Control.SIZE_EXPAND_FILL
			ok.pressed.connect(func(): game.stay_unit())
			ok.set_meta("fallback", true)
			row.add_child(ok)
		if acts.get("unseen_tile", false):
			var keep := Ui.button("Keep Move")
			keep.tooltip_text = "Keep the move without ending the unit's turn: see what it sees from here, then act (no undo)"
			keep.size_flags_horizontal = Control.SIZE_EXPAND_FILL
			keep.pressed.connect(func(): game.keep_move())
			keep.set_meta("fallback", true)
			row.add_child(keep)
		if acts.can_undo:
			var undo := Ui.button("Undo Move")
			undo.tooltip_text = "Take the move back; the unit can move again"
			undo.size_flags_horizontal = Control.SIZE_EXPAND_FILL
			undo.pressed.connect(func(): game.undo_move())
			undo.set_meta("fallback", true)
			row.add_child(undo)
		side_box.add_child(row)
	if acts.get("unseen_tile", false):
		_hint("Unexplored ground: Keep Move to see what is here and act, or Undo Move to take it back.")
	var hints := PackedStringArray()
	if not acts.moves.is_empty():
		hints.append("blue: move")
	if not acts.attacks.is_empty():
		hints.append("red: attack")
	if not acts.heals.is_empty():
		hints.append("green: heal")
	if not acts.converts.is_empty():
		hints.append("gold: convert")
	if not acts.merges.is_empty():
		hints.append("cyan: merge")
	if not hints.is_empty():
		_hint("Click a highlighted tile (or move the cursor there and press Enter / A) — " + ", ".join(hints) + ".")
	if not acts.powers.is_empty():
		_section("Hero Powers")
		for p in acts.powers:
			var tip := LibraryView.wrap_text(LibraryView.hero_power_text(p.name))
			if p.error == null:
				tip += "\n\nAffects %d unit(s)" % p.affected.size()
			_action_button(p.name, p, tip)
	if not acts.others.is_empty():
		_section("Actions")
		for o in acts.others:
			var btn := _action_button(o.label, o)
			if o.has("confirm"):
				for c in btn.pressed.get_connections():
					btn.pressed.disconnect(c.callable)
				btn.pressed.connect(show_confirm.bind(o.confirm, o))
	# Only what could be placed here now; what is unaffordable stays, greyed out. A Town Center
	# that only stands too close to another stays too: choosing it shows where it cannot go.
	var builds: Array = acts.builds.filter(func(b):
		return b.get("placeable", true) or b.get("too_close") != null)
	if not builds.is_empty():
		_section("Build")
		for b in builds:
			var a := {"error": b.error if b.get("too_close") == null else null, "command": null}
			var btn := _action_button("%s — %s" % [b.name, Ui.cost_text(b.cost)], a)
			for c in btn.pressed.get_connections():
				btn.pressed.disconnect(c.callable)
			btn.pressed.connect(func(): game.choose_build(b))


## A stat the player may not see yet (null): Defense and Sight on an unseen tile hold its
## terrain bonuses.
static func _stat_or_unknown(v) -> String:
	return "?" if v == null else str(int(v))


func show_building(acts: Dictionary, terrain: String) -> void:
	var b: Dictionary = acts.info
	var state := PackedStringArray()
	if not b.complete:
		state.append("Under construction")
	if not b.active:
		state.append("Inactive")
	_side_header(Art.building_texture(b.kind, b.civ, b.complete), b.name, int(b.owner), ", ".join(state))
	var stats := [["Health", int(b.hp)], ["Defense", int(b.def)], ["Defense_Boost", "%d%%" % int(b.defense_boost)]]
	if int(b.food_income) > 0:
		stats.append(["Food_Income", int(b.food_income)])
	if int(b.gold_income) > 0:
		stats.append(["Gold_Income", int(b.gold_income)])
	if b.get("attack") != null:
		stats.append(["Attack", int(b.attack)])
		stats.append(["Range", int(b.attack_range)])
	_stats(stats)
	_hint("On " + game.pretty(terrain))
	if int(b.get("walls", 0)) > 0:
		_hint("Walls: level %d of %d" % [int(b.walls), int(b.max_walls)])
	_library_link(LibraryView.building_page(b.kind))
	if not acts.has("train"):
		return
	if b.get("attack") != null:
		if b.has_fired:
			_hint("Has fired this turn")
		elif not acts.fires.is_empty():
			_hint("Click a red tile to fire at an enemy unit.")
	if not acts.others.is_empty():
		_section("Actions")
		for o in acts.others:
			_action_button("%s — %s" % [o.label, Ui.cost_text(o.cost)], o, LibraryView.wrap_text(o.tooltip))
	if not acts.train.is_empty():
		_section("Train")
		for t in acts.train:
			var page := LibraryView.unit_page(t.kind)
			var btn := _action_button("%s — %s" % [t.name, Ui.cost_text(t.cost)], t, LibraryView.page_excerpt(page), page)
			btn.icon = Art.unit_texture(t.kind, b.civ)
			btn.expand_icon = true
			btn.custom_minimum_size = Vector2(0, 44)
	var open: Array = acts.research.filter(func(r): return not r.researched)
	if not open.is_empty():
		_section("Research")
		var my_age: String = game.view.players[int(game.view.viewer)].age
		var last_age := ""
		for r in _by_age(open):
			if r.age != last_age:
				last_age = r.age
				_hint(_age_heading(r.age, my_age))
			var label := "%s — %s" % [r.name, Ui.cost_text(r.cost)]
			if r.pending:
				label = r.name + " (in progress)"
			_action_button(label, r, _tech_tip(r, my_age), LibraryView.tech_page(r.tech))
	var done: Array = acts.research.filter(func(r): return r.researched)
	if not done.is_empty():
		_hint("Researched: " + ", ".join(PackedStringArray(done.map(func(r): return r.name))))


func show_tile(terrain: String, record: Dictionary) -> void:
	_side_header(Art.terrain_display(terrain), game.pretty(terrain), -1, "")
	if record.is_empty():
		return
	var speed = record.get("speed_cost")
	_stats([
		["Speed", "—" if speed == null else str(int(speed))],
		["Sight", "-%d" % int(record.sight_cost)],
		["Defense_Boost", "%+d%%" % int(record.defense_boost)],
		["Range_Boost", "%+d" % int(record.range_boost)],
		["Sight_Boost", "+%d" % int(record.sight_boost)],
	])
	_hint("Movement cost, sight cost, defense bonus, range bonus and sight bonus for units here.")


# --- Message log and toasts ------------------------------------------------------------------

func _build_log() -> void:
	var p := PanelContainer.new()
	var style := Ui.panel_style()
	style.bg_color.a = 0.75
	style.set_content_margin_all(8)
	p.add_theme_stylebox_override("panel", style)
	p.set_anchors_preset(Control.PRESET_BOTTOM_LEFT)
	p.offset_top = -170
	p.offset_bottom = -8
	p.offset_left = 8
	p.offset_right = 520
	p.mouse_filter = Control.MOUSE_FILTER_IGNORE
	add_child(p)
	log_label = RichTextLabel.new()
	log_label.bbcode_enabled = true
	log_label.scroll_following = true
	log_label.add_theme_font_size_override("normal_font_size", 14)
	log_label.mouse_filter = Control.MOUSE_FILTER_IGNORE
	p.add_child(log_label)
	controls.log = p


# --- Objectives ----------------------------------------------------------------------------

func _build_objectives() -> void:
	objectives_panel = PanelContainer.new()
	var style := Ui.panel_style()
	style.bg_color.a = 0.85
	style.set_content_margin_all(10)
	objectives_panel.add_theme_stylebox_override("panel", style)
	objectives_panel.position = Vector2(8, 60)
	objectives_panel.custom_minimum_size = Vector2(380, 0)
	objectives_panel.visible = false
	add_child(objectives_panel)
	var v := VBoxContainer.new()
	v.add_theme_constant_override("separation", 4)
	objectives_panel.add_child(v)
	var head := HBoxContainer.new()
	var title := Ui.label("Objectives", 16)
	title.add_theme_color_override("font_color", Ui.PANEL_BORDER)
	title.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	head.add_child(title)
	var fold := Button.new()
	fold.text = "−"
	fold.flat = true
	fold.focus_mode = Control.FOCUS_NONE
	fold.tooltip_text = "Show or hide the objectives"
	fold.pressed.connect(func():
		objectives_open = not objectives_open
		fold.text = "−" if objectives_open else "+"
		objectives_box.visible = objectives_open)
	head.add_child(fold)
	v.add_child(head)
	task_label = Ui.label("", 15)
	task_label.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	task_label.custom_minimum_size = Vector2(360, 0)
	task_label.add_theme_color_override("font_color", Color("ffe7a0"))
	task_label.visible = false
	v.add_child(task_label)
	objectives_box = VBoxContainer.new()
	v.add_child(objectives_box)
	controls.objectives = objectives_panel


## Lists `mission`'s objectives (the view's "mission", or null outside missions).
func update_objectives(mission) -> void:
	if mission == _last_mission:
		return
	_last_mission = mission
	for c in objectives_box.get_children():
		c.queue_free()
	if mission == null:
		objectives_panel.visible = task_label.visible
		return
	objectives_panel.visible = true
	for o in mission.objectives:
		var condition: bool = o.get("condition", false)
		var mark := "!" if condition else ("✓" if o.met else ("★" if o.bonus else "•"))
		var l := Ui.label("%s  %s" % [mark, o.text], 14)
		l.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		l.custom_minimum_size = Vector2(360, 0)
		var c := Color("ffcf7a") if condition else (Color("8fe07a") if o.met else (Ui.TEXT_DIM if o.bonus else Color.WHITE))
		l.add_theme_color_override("font_color", c)
		if o.bonus:
			l.tooltip_text = "Bonus objective: not needed to win"
		objectives_box.add_child(l)


## The advisor's current task, above the objectives; "" hides it.
func set_task(text: String) -> void:
	task_label.text = ("▸ " + text) if text != "" else ""
	task_label.visible = text != ""
	objectives_panel.visible = task_label.visible or _last_mission != null


func update_log(messages: Array) -> void:
	var lines := PackedStringArray()
	for m in messages.slice(max(0, messages.size() - 30)):
		lines.append("[color=#c8a060]Day %d[/color]  %s" % [int(m.round), m.text])
	log_label.text = "\n".join(lines)


func show_toast(text: String, error := false) -> void:
	toast.text = text
	toast.add_theme_color_override("font_color", Color("ff7b6b") if error else Color.WHITE)
	toast.modulate.a = 1.0
	var tw := create_tween()
	tw.tween_interval(2.5)
	tw.tween_property(toast, "modulate:a", 0.0, 0.6)


# --- Overlays --------------------------------------------------------------------------------

func close_overlay() -> void:
	if overlay:
		overlay.queue_free()
		overlay = null
		overlay_closable = false
		overlay_toggle = ""
		_refocus_side.call_deferred()


## Circle / Esc closes an overlay that has a Close or Cancel button, and so does the button
## that opened it (Start for End Turn, Back for the Game Menu, …).
func _unhandled_input(event: InputEvent) -> void:
	if overlay == null or not overlay_closable:
		return
	if event.is_action_pressed("ui_cancel") or (overlay_toggle != "" and event.is_action_pressed(overlay_toggle)):
		get_viewport().set_input_as_handled()
		close_overlay()


## `toggle`: the action that opened the overlay, which closes it again when pressed.
func _overlay(dim: float, closable := true, toggle := "") -> VBoxContainer:
	close_overlay()
	overlay_closable = closable
	overlay_toggle = toggle
	overlay = ColorRect.new()
	(overlay as ColorRect).color = Color(0.05, 0.03, 0.01, dim)
	overlay.set_anchors_preset(Control.PRESET_FULL_RECT)
	add_child(overlay)
	var c := CenterContainer.new()
	c.set_anchors_preset(Control.PRESET_FULL_RECT)
	overlay.add_child(c)
	var p := PanelContainer.new()
	p.add_theme_stylebox_override("panel", Ui.panel_style())
	c.add_child(p)
	var v := VBoxContainer.new()
	v.add_theme_constant_override("separation", 10)
	v.custom_minimum_size = Vector2(380, 0)
	p.add_child(v)
	# Once the caller has filled it in.
	(func(): Controls.link_rows(c)).call_deferred()
	return v


## Asks before an action that cannot be taken back (Demolish), then submits it.
func show_confirm(question: String, action: Dictionary) -> void:
	var v := _overlay(0.35)
	var q := Ui.label(question, 16)
	q.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	v.add_child(q)
	var h := HBoxContainer.new()
	h.alignment = BoxContainer.ALIGNMENT_CENTER
	h.add_theme_constant_override("separation", 16)
	var go := Ui.button("  Yes  ")
	go.pressed.connect(func():
		close_overlay()
		game.submit_action(action))
	h.add_child(go)
	var no := Ui.button("  Cancel  ")
	no.pressed.connect(close_overlay)
	h.add_child(no)
	v.add_child(h)
	no.grab_focus.call_deferred()


## Between hotseat turns: waits until the next player is ready, over a black screen if `hide_map`.
func show_handoff(player: int, day: int, hide_map := true) -> void:
	var v := _overlay(1.0 if hide_map else 0.35, false)
	var t := Ui.heading("Day %d" % day)
	t.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	v.add_child(t)
	var n := Ui.label(game.player_name(player) + "'s turn", 24)
	n.add_theme_color_override("font_color", Art.player_color(player).lightened(0.3))
	n.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	v.add_child(n)
	var b := Ui.button("Begin Turn")
	b.pressed.connect(func():
		close_overlay()
		game.begin_turn())
	v.add_child(b)
	b.grab_focus.call_deferred()


func show_battle_preview(attacker: Dictionary, attack: Dictionary) -> void:
	var v := _overlay(0.35)
	var tile: Array = attack.tiles[0]
	var at := Vector2i(int(tile[0]), int(tile[1]))
	var from: Vector2i = game.board.selected_tile
	game.ui_event.emit("preview", {"terrain": game.terrain_layer.terrain_at(at),
		"ranged": absi(at.x - from.x) + absi(at.y - from.y) > 1})
	v.add_child(Ui.heading("Battle Preview"))
	var bd: Dictionary = attack.breakdown
	var g := GridContainer.new()
	g.columns = 3
	g.add_theme_constant_override("h_separation", 20)
	for s in ["", "Attacker", "Defender"]:
		g.add_child(Ui.label(s, 15))
	g.add_child(Ui.label("Unit", 15))
	g.add_child(Ui.label(attacker.name, 15))
	g.add_child(Ui.label(attack.target.name, 15))
	g.add_child(Ui.label("HP", 15))
	g.add_child(Ui.label("%d → %d" % [int(bd.attacker.current_hp), int(attack.attacker_hp)], 15))
	g.add_child(Ui.label("%d → %d" % [int(bd.defender.current_hp), int(attack.defender_hp)], 15))
	g.add_child(Ui.label("ATK", 15))
	g.add_child(_stat_label(bd.attacker, "atk"))
	g.add_child(_stat_label(bd.defender, "atk") if attack.countered else Ui.label("—", 15))
	g.add_child(Ui.label("DEF", 15))
	g.add_child(_stat_label(bd.attacker, "def"))
	g.add_child(_stat_label(bd.defender, "def"))
	v.add_child(g)
	var mods := PackedStringArray()
	for side_name in ["attacker", "defender"]:
		for kind in ["atk_modifiers", "def_modifiers"]:
			for m in bd[side_name][kind]:
				mods.append("%s %s: %s" % [side_name.capitalize(), kind.substr(0, 3).to_upper(), _modifier_text(m)])
	if not mods.is_empty():
		var l := Ui.label("\n".join(mods), 13)
		l.add_theme_color_override("font_color", Ui.TEXT_DIM)
		v.add_child(l)
	var notes := PackedStringArray()
	if attack.defender_first:
		notes.append("The defender strikes first.")
	if not attack.countered:
		notes.append("No counterattack.")
	if attack.defender_killed:
		notes.append("The target will be destroyed.")
	if attack.attacker_killed:
		notes.append("Your unit will die.")
	var fav: String = bd.favorability
	notes.append({"Favorable": "Favorable", "Unfavorable": "Unfavorable", "Even": "Even"}.get(fav, fav) + " battle.")
	var n := Ui.label(" ".join(notes), 15)
	n.add_theme_color_override("font_color", {"Favorable": Color("8fe07a"), "Unfavorable": Color("ff7b6b")}.get(fav, Color.WHITE))
	n.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	v.add_child(n)
	var h := HBoxContainer.new()
	h.alignment = BoxContainer.ALIGNMENT_CENTER
	h.add_theme_constant_override("separation", 16)
	var go := Ui.button("  Attack  ")
	go.pressed.connect(func():
		close_overlay()
		game.confirm_attack(attack))
	h.add_child(go)
	var no := Ui.button("  Cancel  ")
	no.pressed.connect(close_overlay)
	h.add_child(no)
	v.add_child(h)
	go.grab_focus.call_deferred()


## A battle-preview stat: "40 → 52 (+12)" when the modifiers change it, green for a gain and
## red for a loss; just the value otherwise.
func _stat_label(side: Dictionary, stat: String) -> Label:
	var eff := int(side["effective_" + stat])
	var base := int(side.get("base_" + stat, eff))
	if base == eff:
		return Ui.label(str(eff), 15)
	var l := Ui.label("%d → %d (%+d)" % [base, eff, eff - base], 15)
	l.add_theme_color_override("font_color", Color("8fe07a") if eff > base else Color("ff7b6b"))
	return l


func _modifier_text(m) -> String:
	if m is Dictionary:
		for k in m:
			var body = m[k]
			var pct = body.get("pct", 0) if body is Dictionary else 0
			var name: String = game.pretty(k)
			if body is Dictionary and body.has("ability"):
				name = game.pretty(body.ability)
			elif body is Dictionary and body.has("tech"):
				name = game.pretty(body.tech)
			return "%s %+d%%" % [name, int(pct)]
	return str(m)


func show_results(outcome: Dictionary) -> void:
	if not Session.lesson.is_empty() and game.view.get("mission") != null and game.view.mission.goals:
		_lesson_results(int(outcome.winner) == int(game.view.viewer))
		return
	var v := _overlay(0.8, false)
	var t := Ui.heading("Victory!")
	t.add_theme_font_size_override("font_size", 40)
	t.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	v.add_child(t)
	var w := Ui.label(game.player_name(int(outcome.winner)) + " wins", 22)
	w.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	v.add_child(w)
	var by_id := {}
	for p in game.view.players:
		by_id[int(p.id)] = p
	var ranked: Array = outcome.ranking.map(func(id): return by_id[int(id)])
	_score_board(v, ranked, true)
	var b := Ui.button("Main Menu")
	b.pressed.connect(Session.goto_menu)
	v.add_child(b)
	b.grab_focus.call_deferred()


## The end of a lesson: its objectives, then the next lesson, a retry or the tutorial menu.
func _lesson_results(won: bool) -> void:
	var v := _overlay(0.8, false)
	var campaign: bool = game.script_dialog != null
	var t := Ui.heading(("Mission complete!" if won else "Mission failed") if campaign \
		else ("Lesson complete!" if won else "Lesson failed"))
	t.add_theme_font_size_override("font_size", 36)
	t.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	v.add_child(t)
	var name := Ui.label(Session.lesson.title, 20)
	name.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	v.add_child(name)
	if not won and game.director != null and game.director.failure_reason() != "":
		var why := Ui.label(game.director.failure_reason(), 16)
		why.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		why.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
		v.add_child(why)
	for o in game.view.mission.objectives:
		if o.get("condition", false) and o.met:
			continue
		var mark := "✓" if o.met else "✗"
		var l := Ui.label("%s  %s%s" % [mark, o.text, "  (bonus)" if o.bonus else ""], 16)
		l.add_theme_color_override("font_color", Color("8fe07a") if o.met else Ui.TEXT_DIM)
		v.add_child(l)
	# The original's closing story for a won mission.
	if won:
		for para in Session.lesson.get("debriefing", []):
			var story := Ui.label(para, 15)
			story.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
			story.custom_minimum_size = Vector2(640, 0)
			story.add_theme_color_override("font_color", Color("d8cfb8"))
			v.add_child(story)
	var id: String = Session.lesson.id
	if won:
		Session.mark_lesson_done(id)
	var h := HBoxContainer.new()
	h.alignment = BoxContainer.ALIGNMENT_CENTER
	h.add_theme_constant_override("separation", 12)
	var next_id := Session.next_lesson(id)
	if won and next_id != "":
		var next := Ui.button("  Next Mission  " if campaign else "  Next Lesson  ")
		next.pressed.connect(func(): Session.start_lesson(next_id, Session.lesson.get("advisor", true)))
		h.add_child(next)
		next.grab_focus.call_deferred()
	if not won and not Session.morning.is_empty():
		var morning := Ui.button("Retry from this morning")
		morning.pressed.connect(func():
			close_overlay()
			game.retry_morning())
		h.add_child(morning)
	var retry := Ui.button("Replay" if won else "Retry")
	retry.pressed.connect(func(): Session.start_lesson(id, Session.lesson.get("advisor", true)))
	h.add_child(retry)
	var menu := Ui.button("Tutorial Menu")
	menu.pressed.connect(Session.goto_tutorial)
	h.add_child(menu)
	v.add_child(h)
	if not (won and next_id != ""):
		retry.grab_focus.call_deferred()


## Every player's latest score by category, and the score graph over the days.
func show_scores() -> void:
	var v := _overlay(0.6)
	var t := Ui.heading("Scores — Day %d" % int(game.view.round))
	t.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	v.add_child(t)
	var ranked: Array = game.view.players.duplicate()
	ranked.sort_custom(func(a, b): return int(a.score.total) > int(b.score.total))
	_score_board(v, ranked, false)
	var close := Ui.button("Close")
	close.pressed.connect(close_overlay)
	v.add_child(close)
	close.grab_focus.call_deferred()


## The score table for `players` in the given order, then the graph with a category picker.
func _score_board(v: VBoxContainer, players: Array, numbered: bool) -> void:
	var g := GridContainer.new()
	g.columns = 1 + SCORE_COLUMNS.size()
	g.add_theme_constant_override("h_separation", 22)
	g.add_theme_constant_override("v_separation", 4)
	g.add_child(Ui.label("", 14))
	for c in SCORE_COLUMNS:
		var l := Ui.label(c, 14)
		l.add_theme_color_override("font_color", Ui.PANEL_BORDER)
		l.horizontal_alignment = HORIZONTAL_ALIGNMENT_RIGHT
		g.add_child(l)
	var rank := 1
	for p in players:
		var id := int(p.id)
		var who: String = game.player_name(id)
		if numbered:
			who = "%d.  %s" % [rank, who]
		if p.get("defeated", false):
			who += " — defeated"
		var n := Ui.label(who, 16)
		n.add_theme_color_override("font_color", Art.player_color(id).lightened(0.3))
		g.add_child(n)
		for c in SCORE_COLUMNS:
			var l := Ui.label(str(int(p.score[c.to_lower()])), 16)
			l.horizontal_alignment = HORIZONTAL_ALIGNMENT_RIGHT
			g.add_child(l)
		rank += 1
	v.add_child(g)
	var graph := ScoreGraph.new()
	graph.set_players(players)
	var pick := OptionButton.new()
	for c in SCORE_COLUMNS:
		pick.add_item(c + " score")
	pick.item_selected.connect(func(i): graph.set_category(SCORE_COLUMNS[i].to_lower()))
	var row := HBoxContainer.new()
	row.add_child(Ui.label("Over the days:", 14))
	row.add_child(pick)
	v.add_child(HSeparator.new())
	v.add_child(row)
	v.add_child(graph)


func show_game_menu() -> void:
	var v := _overlay(0.5, true, "game_menu")
	v.add_child(Ui.heading("Game Menu"))
	if Session.is_hosting():
		var hint := Ui.label("Hosting online. " + Session.join_hint(), 14)
		hint.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		hint.custom_minimum_size = Vector2(320, 0)
		v.add_child(hint)
	var resume := Ui.button("Resume")
	resume.pressed.connect(close_overlay)
	v.add_child(resume)
	var save := Ui.button("Save Game")
	save.pressed.connect(func():
		var err := Session.save_game()
		close_overlay()
		show_toast("Saved (day %d)" % int(game.view.round) if err == "" else "Save failed: " + err, err != ""))
	v.add_child(save)
	var load_button := MenuButton.new()
	load_button.text = "Load Game"
	load_button.flat = false
	if Session.fill_load_menu(load_button.get_popup(), func(err): show_toast(err, true)):
		v.add_child(load_button)
	else:
		load_button.free()
	var library := Ui.button("Great Library")
	library.pressed.connect(show_library.bind(""))
	v.add_child(library)
	var keys := Ui.button("Controls (F1)")
	keys.pressed.connect(show_controls)
	v.add_child(keys)
	v.add_child(HSeparator.new())
	Audio.add_volume_sliders(v)
	v.add_child(HSeparator.new())
	if game.director != null:
		game.director.add_menu_items(v)
	var quit := Ui.button("Quit to Main Menu")
	quit.pressed.connect(Session.goto_menu)
	v.add_child(quit)
	resume.grab_focus.call_deferred()


## The Great Library over the game, open at `page`; it replaces any other overlay.
func show_library(page: String) -> void:
	close_overlay()
	var lib := LibraryView.make(page)
	lib.closed.connect(func():
		overlay = null
		_refocus_side.call_deferred())
	overlay = lib
	add_child(lib)


# --- Research, Empire Review, End Turn, Controls ---------------------------------------------

## A scrolling list for an overlay that may outgrow the screen; scrolls to the focused button.
func _scroll_list(v: VBoxContainer, height: float) -> VBoxContainer:
	var scroll := ScrollContainer.new()
	scroll.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	scroll.follow_focus = true
	scroll.custom_minimum_size = Vector2(520, height)
	v.add_child(scroll)
	var list := VBoxContainer.new()
	list.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	list.add_theme_constant_override("separation", 6)
	scroll.add_child(list)
	return list


## An overlay button that submits `action` and closes the overlay.
func _overlay_action(parent: Control, text: String, action: Dictionary, tooltip := "") -> Button:
	var b := Ui.button(text)
	b.alignment = HORIZONTAL_ALIGNMENT_LEFT
	var err = action.get("error")
	b.disabled = err != null or not game.my_turn()
	b.tooltip_text = tooltip if err == null else (tooltip + ("\n\n" if tooltip != "" else "") + str(err))
	b.pressed.connect(func():
		close_overlay()
		game.submit_action(action))
	parent.add_child(b)
	return b


## What the player's own buildings offer now, by tech: each with its command, `error` (null
## when it can be started now) and the `building` that offers it.
func _offered_research() -> Dictionary:
	var offered := {}
	for b in game.view.buildings:
		if int(b.owner) != int(game.view.viewer) or not b.complete:
			continue
		var ba: Dictionary = Session.building_actions(int(b.id), game.viewer)
		for r in ba.get("research", []):
			if not offered.has(r.tech):
				var entry: Dictionary = r.duplicate()
				entry.building = ba.info.name
				offered[r.tech] = entry
	return offered


## What the player could research right now (affordable, nothing being researched today):
## Age Up first, then the techs, by name.
func research_suggestions() -> PackedStringArray:
	var out := PackedStringArray()
	var me: Dictionary = game.view.players[int(game.view.viewer)]
	var age_up = game.player_actions.get("age_up")
	if age_up is Dictionary and age_up.get("cost") and age_up.get("error") == null:
		out.append("Age Up to %s" % _next_age(me.age))
	var techs := _offered_research().values().filter(func(r): return r.get("error") == null)
	techs.sort_custom(func(a, b): return str(a.name) < str(b.name))
	for r in techs:
		out.append(str(r.name))
	return out


## The End Turn button: ends the turn, unless the player could still research something; then
## it asks first, suggesting that.
func request_end_turn() -> void:
	if research_suggestions().is_empty():
		game.end_turn()
	else:
		show_end_turn_confirm()


## The research menu (MANUAL.md, Research and Technologies): every technology in the game by
## age, each with the building that offers it (or that it still needs), researched ones
## included, plus Age Up and cancelling the day's research. One research a day, as at the buildings themselves.
func show_research() -> void:
	var v := _overlay(0.6, true, "research_menu")
	var t := Ui.heading("Research")
	t.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	v.add_child(t)
	var me: Dictionary = game.view.players[int(game.view.viewer)]
	var acts: Dictionary = game.player_actions
	if me.pending:
		var l := Ui.label("Researching: %s (ready at the start of your next turn)" % me.pending.name, 15)
		l.add_theme_color_override("font_color", Color("ffe7a0"))
		v.add_child(l)
		if acts.cancel.error == null:
			_overlay_action(v, "Cancel %s (full refund)" % me.pending.name, acts.cancel)
	var list := _scroll_list(v, 520)
	var age_up: Dictionary = acts.age_up
	if age_up.cost or acts.age_up_techs_required != null:
		# Without its cost, the reason it is not offered yet (e.g. the techs it needs).
		var what: String = Ui.cost_text(age_up.cost) if age_up.cost else str(age_up.error)
		_overlay_action(list, "Age Up to %s — %s" % [_next_age(me.age), what], age_up,
			"Advance to %s (%d techs this age)" % [_next_age(me.age), int(me.techs_this_age)])
	var offered := _offered_research()
	# Every tech in the game: the offered ones, plus those whose building is not built yet.
	var techs := []
	for tech in acts.get("techs", []):
		if offered.has(tech.tech):
			techs.append(offered[tech.tech])
		else:
			var entry: Dictionary = tech.duplicate()
			entry.building = tech.building_name
			entry.locked = not tech.researched
			techs.append(entry)
	# Grouped by age, oldest first, researched ones included; a later age's techs are marked
	# as not yet available, and a tech whose building is missing says which building it needs.
	var last_age := ""
	# Selected first: the first tech of the player's own age that can be started now.
	var current: Button = null
	for r in _by_age(techs):
		if r.age != last_age:
			last_age = r.age
			var head := Ui.label(_age_heading(r.age, me.age), 15)
			var future := Ui.age_number(r.age) > Ui.age_number(me.age)
			head.add_theme_color_override("font_color", Ui.TEXT_DIM if future else Ui.PANEL_BORDER)
			if list.get_child_count() > 0:
				list.add_child(HSeparator.new())
			list.add_child(head)
		if r.researched:
			# Researched: listed for reference, with its tooltip, but not a button to press.
			var l := Ui.label("✓ %s   (%s) — researched" % [r.name, r.building], 15)
			l.add_theme_color_override("font_color", Color("8fe07a"))
			FocusTip.explain(l, _tech_tip(r, me.age))
			list.add_child(l)
			continue
		if r.get("locked", false):
			var lb := Ui.button("%s — %s   (needs %s)" % [r.name, Ui.cost_text(r.cost), r.building])
			lb.alignment = HORIZONTAL_ALIGNMENT_LEFT
			lb.disabled = true
			lb.tooltip_text = _tech_tip(r, me.age)
			list.add_child(lb)
			continue
		var label := "%s — %s   (%s)" % [r.name, Ui.cost_text(r.cost), r.building]
		if r.pending:
			label = "%s (in progress)   (%s)" % [r.name, r.building]
		var b := _overlay_action(list, label, r, _tech_tip(r, me.age))
		if current == null and r.age == me.age and not b.disabled:
			current = b
	if list.get_child_count() == 0:
		list.add_child(Ui.label("No technologies in this match.", 15))
	# As tall as the list, up to the given height; then it scrolls.
	list.get_parent().custom_minimum_size.y = minf(520, list.get_combined_minimum_size().y)
	var close := Ui.button("Close")
	close.pressed.connect(close_overlay)
	v.add_child(close)
	var first: Control = current if current != null else Controls.first_focusable(v)
	(first if first != null else close).grab_focus.call_deferred()


## Research entries sorted by the age that unlocks them (stable within an age).
func _by_age(entries: Array) -> Array:
	var out := entries.duplicate()
	var order := {}
	for i in out.size():
		order[out[i].tech] = i
	out.sort_custom(func(a, b):
		var na := Ui.age_number(a.age)
		var nb := Ui.age_number(b.age)
		return na < nb if na != nb else order[a.tech] < order[b.tech])
	return out


## "Age 3 · Castle", marked when it is a later age than the player's.
func _age_heading(age: String, my_age: String) -> String:
	if Ui.age_number(age) > Ui.age_number(my_age):
		return "%s — future age, not yet available" % Ui.age_name(age)
	return Ui.age_name(age)


func _tech_tip(r: Dictionary, my_age: String) -> String:
	var head := Ui.age_name(r.age)
	if Ui.age_number(r.age) > Ui.age_number(my_age):
		head += " (you are in %s)" % Ui.age_name(my_age)
	return "%s\n%s" % [head, LibraryView.tech_tooltip(r.tech)]


## The age after `age`, as "Age 3 · Castle".
func _next_age(age: String) -> String:
	var n := Ui.age_number(age)
	return Ui.age_name(Ui.AGES[n]) if n > 0 and n < Ui.AGES.size() else "the next age"


## The Empire Review (MANUAL.md): income per day, units and villagers, Town Centers and the
## caps, with trading and the scores to hand.
func show_empire_review() -> void:
	var v := _overlay(0.6, true, "empire_review")
	var t := Ui.heading("Empire Review — Day %d" % int(game.view.round))
	t.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	v.add_child(t)
	var viewer := int(game.view.viewer)
	var me: Dictionary = game.view.players[viewer]
	var inc: Dictionary = me.income if me.income else {"food": 0, "gold": 0}
	var own_units: Array = game.view.units.filter(func(u): return int(u.owner) == viewer)
	var villagers := own_units.filter(func(u): return u.kind == "VILLAGER").size()
	var tcs: Array = game.view.buildings.filter(func(b): return int(b.owner) == viewer and b.kind == "TOWN_CENTER")
	var tcs_done := tcs.filter(func(b): return b.complete).size()
	var tc_text := "%d" % tcs_done
	if me.get("town_center_cap") != null:
		tc_text += " / %d" % int(me.town_center_cap)
	if tcs.size() > tcs_done:
		tc_text += "  (+%d being built)" % (tcs.size() - tcs_done)
	var rows := [
		["Food", "%d   (+%d a day)" % [int(me.food), int(inc.food)]],
		["Gold", "%d   (+%d a day)" % [int(me.gold), int(inc.gold)]],
		["Units", "%d / %d" % [int(me.unit_count), int(me.unit_cap)]],
		["Villagers", str(villagers)],
		["Ready to move", str(game.ready_units().size())],
		["Town Centers", tc_text],
		["Age", "%s (%d techs this age)" % [Ui.age_name(me.age), int(me.techs_this_age)]],
		["Researching", me.pending.name if me.pending else "—"],
	]
	var g := GridContainer.new()
	g.columns = 2
	g.add_theme_constant_override("h_separation", 28)
	g.add_theme_constant_override("v_separation", 6)
	for r in rows:
		var k := Ui.label(r[0], 16)
		k.add_theme_color_override("font_color", Ui.PANEL_BORDER)
		g.add_child(k)
		g.add_child(Ui.label(r[1], 16))
	v.add_child(g)
	var acts: Dictionary = game.player_actions
	v.add_child(HSeparator.new())
	var give := int(acts.trade_give)
	var get := int(acts.trade_receive)
	_overlay_action(v, "Trade: buy %d food for %d gold" % [get, give], acts.buy_food)
	_overlay_action(v, "Trade: buy %d gold for %d food" % [get, give], acts.buy_gold)
	var h := HBoxContainer.new()
	h.alignment = BoxContainer.ALIGNMENT_CENTER
	h.add_theme_constant_override("separation", 16)
	var research := Ui.button("Research")
	research.pressed.connect(show_research)
	h.add_child(research)
	var scores := Ui.button("Scores")
	scores.pressed.connect(show_scores)
	h.add_child(scores)
	var close := Ui.button("Close")
	close.pressed.connect(close_overlay)
	h.add_child(close)
	v.add_child(h)
	close.grab_focus.call_deferred()


## Asks before ending the turn (End Turn from the keyboard or controller, or the button when
## something could still be researched): how many units have not moved, and what the player
## could research today, with a button to open Research instead.
func show_end_turn_confirm() -> void:
	var v := _overlay(0.35, true, "end_turn")
	var n: int = game.ready_units().size()
	var q := Ui.label("End your turn?" + ("" if n == 0 else "\n%d unit%s ha%s not moved." % [n, "" if n == 1 else "s", "s" if n == 1 else "ve"]), 18)
	q.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	v.add_child(q)
	var can := research_suggestions()
	if not can.is_empty():
		const SHOWN := 3
		var names := ", ".join(can.slice(0, SHOWN))
		if can.size() > SHOWN:
			names += " and %d more" % (can.size() - SHOWN)
		var tip := Ui.label("You can still research today: %s." % names, 15)
		tip.add_theme_color_override("font_color", Color("ffe7a0"))
		tip.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
		tip.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		tip.custom_minimum_size = Vector2(420, 0)
		v.add_child(tip)
	var h := HBoxContainer.new()
	h.alignment = BoxContainer.ALIGNMENT_CENTER
	h.add_theme_constant_override("separation", 16)
	var go := Ui.button("  End Turn  ")
	go.pressed.connect(func():
		close_overlay()
		game.end_turn())
	h.add_child(go)
	if not can.is_empty():
		var research := Ui.button("  Research  ")
		research.pressed.connect(func():
			close_overlay()
			show_research())
		h.add_child(research)
	var no := Ui.button("  Cancel  ")
	no.pressed.connect(close_overlay)
	h.add_child(no)
	v.add_child(h)
	go.grab_focus.call_deferred()


## Every key and controller button (Controls.HELP). F1 opens it during a match and closes it again.
func show_controls() -> void:
	var v := _overlay(0.6, true, "controls_help")
	v.add_child(Ui.heading("Controls"))
	var g := GridContainer.new()
	g.columns = 3
	g.add_theme_constant_override("h_separation", 28)
	g.add_theme_constant_override("v_separation", 4)
	for c in ["", "Keyboard", "Controller"]:
		var l := Ui.label(c, 15)
		l.add_theme_color_override("font_color", Ui.PANEL_BORDER)
		g.add_child(l)
	for row in Controls.HELP:
		for c in row:
			g.add_child(Ui.label(c, 15))
	v.add_child(g)
	var close := Ui.button("Close")
	close.pressed.connect(close_overlay)
	v.add_child(close)
	close.grab_focus.call_deferred()
