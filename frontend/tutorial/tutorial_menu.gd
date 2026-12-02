extends ColorRect
## The Tutorial screen (Design Docs/TUTORIAL.md §3): the lessons with a tick for each one done,
## the genre question asked once, Rules at a glance for players who know the genre, and the
## brief-mode and advisor-tips switches.

signal closed

## What this game does differently from most turn-based strategy games, each with its lesson.
const GLANCE := [
	["One move, then one action, per unit per day. A moved unit can't act once you select another.", "01_road"],
	["Melee attacks need an enemy beside you; diagonals don't count. Attackers strike first.", "02_bandits"],
	["Damage scales with the striker's health: a wounded unit hits softly.", "02_bandits"],
	["Buildings take a day to build, and the Villager must stay on the site until morning.", "03_town"],
	["Income arrives at the start of your day, from buildings only. Damaged buildings earn less.", "03_town"],
	["Town buildings go beside a Town Center; Towers on its corners.", "04_call_to_arms"],
	["New units arrive at half health and act the next day.", "04_call_to_arms"],
	["The unit cap grows with your income.", "04_call_to_arms"],
	["One research a day, finished next morning. Advancing an age uses that day's research.", "05_new_age"],
	["Capture a town by building your Town Center on its white flag.", "07_siege"],
]

var lessons: Array = []
var list: VBoxContainer
var card: VBoxContainer
var selected := ""


static func make() -> Control:
	var m = load("res://frontend/tutorial/tutorial_menu.gd").new()
	return m


func _ready() -> void:
	Audio.play_menu()
	color = Color(0.05, 0.03, 0.01, 0.85)
	set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	mouse_filter = Control.MOUSE_FILTER_STOP
	lessons = Session.lessons()
	if Session.tutorial().veteran == null:
		_ask_genre()
	else:
		_build()


func _panel() -> VBoxContainer:
	for c in get_children():
		c.queue_free()
	var center := CenterContainer.new()
	center.set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	add_child(center)
	var p := PanelContainer.new()
	p.add_theme_stylebox_override("panel", Ui.panel_style())
	center.add_child(p)
	var v := VBoxContainer.new()
	v.add_theme_constant_override("separation", 12)
	p.add_child(v)
	var title := Label.new()
	title.text = "Tutorial"
	title.add_theme_font_override("font", Ui.title_font())
	title.add_theme_font_size_override("font_size", 40)
	title.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	v.add_child(title)
	return v


func _ask_genre() -> void:
	var v := _panel()
	var q := Ui.label("Have you played turn-based strategy games before?", 20)
	q.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	v.add_child(q)
	var h := HBoxContainer.new()
	h.alignment = BoxContainer.ALIGNMENT_CENTER
	h.add_theme_constant_override("separation", 16)
	var new := Ui.button("  New to them  ")
	new.pressed.connect(_answer.bind(false))
	h.add_child(new)
	var vet := Ui.button("  Yes, show me what's different  ")
	vet.pressed.connect(_answer.bind(true))
	h.add_child(vet)
	v.add_child(h)
	new.grab_focus.call_deferred()


func _answer(veteran: bool) -> void:
	var t := Session.tutorial()
	t.veteran = veteran
	t.brief = veteran
	Session.save_profile()
	if veteran:
		_show_glance()
	else:
		_build()


func _build() -> void:
	var v := _panel()
	var cols := HBoxContainer.new()
	cols.add_theme_constant_override("separation", 24)
	v.add_child(cols)
	list = VBoxContainer.new()
	list.custom_minimum_size = Vector2(360, 0)
	cols.add_child(list)
	card = VBoxContainer.new()
	card.custom_minimum_size = Vector2(440, 360)
	cols.add_child(card)
	var done: Array = Session.tutorial().completed
	var core := 0
	for l in lessons:
		core += 1
		if core == 6:
			var adv := Ui.label("Advanced", 14)
			adv.add_theme_color_override("font_color", Ui.PANEL_BORDER)
			list.add_child(adv)
		var b := Ui.button("%s  %d. %s" % ["✓" if done.has(l.id) else "   ", core, l.title])
		b.alignment = HORIZONTAL_ALIGNMENT_LEFT
		b.pressed.connect(_select.bind(l.id))
		list.add_child(b)
	# Suggest the first lesson not done.
	var next: String = lessons[0].id
	for l in lessons:
		if not done.has(l.id):
			next = l.id
			break
	_select(next)

	var opts := HBoxContainer.new()
	opts.add_theme_constant_override("separation", 16)
	v.add_child(opts)
	var brief := CheckBox.new()
	brief.text = "Brief mode"
	brief.tooltip_text = "The advisor only explains what this game does differently, and skips the genre basics"
	brief.button_pressed = Session.tutorial().brief
	brief.toggled.connect(func(on):
		Session.tutorial().brief = on
		Session.save_profile())
	opts.add_child(brief)
	var tips := CheckBox.new()
	tips.text = "Advisor tips in other games"
	tips.tooltip_text = "Explain each rare rule the first time it comes up in an ordinary game"
	tips.button_pressed = Session.tutorial().tips_enabled
	tips.toggled.connect(func(on):
		Session.tutorial().tips_enabled = on
		Session.tutorial().tips_chosen = true
		Session.save_profile())
	opts.add_child(tips)

	var buttons := HBoxContainer.new()
	buttons.alignment = BoxContainer.ALIGNMENT_CENTER
	buttons.add_theme_constant_override("separation", 16)
	v.add_child(buttons)
	var glance := Ui.button("Rules at a Glance")
	glance.pressed.connect(_show_glance)
	buttons.add_child(glance)
	var ask := Ui.button("Change Experience")
	ask.tooltip_text = "Answer the genre question again"
	ask.pressed.connect(_ask_genre)
	buttons.add_child(ask)
	var close := Ui.button("Close")
	close.pressed.connect(_close)
	buttons.add_child(close)


func _select(id: String) -> void:
	selected = id
	for c in card.get_children():
		c.queue_free()
	var l: Dictionary = {}
	for x in lessons:
		if x.id == id:
			l = x
	card.add_child(Ui.heading(l.title))
	var s := Ui.label(l.summary, 16)
	s.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	s.custom_minimum_size = Vector2(420, 0)
	card.add_child(s)
	card.add_child(HSeparator.new())
	for o in l.objectives:
		var t := Ui.label(("★  " if o.bonus else "•  ") + o.text, 15)
		t.add_theme_color_override("font_color", Ui.TEXT_DIM if o.bonus else Color.WHITE)
		t.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		t.custom_minimum_size = Vector2(420, 0)
		card.add_child(t)
	var spacer := Control.new()
	spacer.size_flags_vertical = Control.SIZE_EXPAND_FILL
	card.add_child(spacer)
	var h := HBoxContainer.new()
	h.add_theme_constant_override("separation", 12)
	var start := Ui.button("  Start  ")
	start.pressed.connect(func(): _start(id, true))
	h.add_child(start)
	var plain := Ui.button("Start without advisor")
	plain.tooltip_text = "Play the lesson as a plain scenario: objectives only"
	plain.pressed.connect(func(): _start(id, false))
	h.add_child(plain)
	card.add_child(h)
	start.grab_focus.call_deferred()


func _start(id: String, advisor: bool) -> void:
	var err := Session.start_lesson(id, advisor)
	if err != "":
		push_error(err)


func _show_glance() -> void:
	var v := _panel()
	var sub := Ui.label("What this game does differently", 18)
	sub.add_theme_color_override("font_color", Ui.PANEL_BORDER)
	sub.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	v.add_child(sub)
	var g := GridContainer.new()
	g.columns = 2
	g.add_theme_constant_override("h_separation", 16)
	g.add_theme_constant_override("v_separation", 8)
	v.add_child(g)
	for row in GLANCE:
		var l := Ui.label("•  " + row[0], 16)
		l.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		l.custom_minimum_size = Vector2(620, 0)
		g.add_child(l)
		var b := Ui.button("Lesson %d" % (_lesson_index(row[1]) + 1))
		b.tooltip_text = "Play the lesson that covers this"
		b.pressed.connect(func(): _start(row[1], true))
		g.add_child(b)
	var tip := Ui.label("Then try lesson 8, a full match, or a game of your own: the advisor explains rarer rules as they come up.", 15)
	tip.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	tip.custom_minimum_size = Vector2(720, 0)
	tip.add_theme_color_override("font_color", Ui.TEXT_DIM)
	v.add_child(tip)
	var h := HBoxContainer.new()
	h.alignment = BoxContainer.ALIGNMENT_CENTER
	h.add_theme_constant_override("separation", 16)
	var match8 := Ui.button("  Play the First Match  ")
	match8.pressed.connect(func(): _start("08_first_match", true))
	h.add_child(match8)
	var all := Ui.button("All Lessons")
	all.pressed.connect(_build)
	h.add_child(all)
	var close := Ui.button("Close")
	close.pressed.connect(_close)
	h.add_child(close)
	v.add_child(h)


func _lesson_index(id: String) -> int:
	for i in lessons.size():
		if lessons[i].id == id:
			return i
	return 0


func _close() -> void:
	closed.emit()
	queue_free()
