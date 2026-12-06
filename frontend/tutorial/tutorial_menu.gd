extends ColorRect
## The Tutorial screen (Design Docs/TUTORIAL.md §3): the original game's tutorial campaign, Joan
## of Arc in six missions, with a tick for each one done and its story; Rules at a Glance for
## players who know the genre; and the advisor-tips switch for ordinary games.

signal closed

## What this game does differently from most turn-based strategy games.
const GLANCE := [
	"One move, then one action, per unit per day. A moved unit can't act once you select another.",
	"Melee attacks need an enemy beside you; diagonals don't count. Attackers strike first.",
	"Damage scales with the striker's health: a wounded unit hits softly.",
	"Buildings take a day to build, and the Villager must stay on the site until morning.",
	"Income arrives at the start of your day, from buildings only. Damaged buildings earn less.",
	"Town buildings go beside a Town Center; Towers on its corners.",
	"New units arrive at half health and act the next day.",
	"The unit cap grows with your income.",
	"One research a day, finished next morning. Advancing an age uses that day's research.",
	"Capture a town by building your Town Center on its white flag.",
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
	title.text = "Tutorial: Joan of Arc"
	title.add_theme_font_override("font", Ui.title_font())
	title.add_theme_font_size_override("font_size", 40)
	title.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	v.add_child(title)
	return v


func _build() -> void:
	var v := _panel()
	var cols := HBoxContainer.new()
	cols.add_theme_constant_override("separation", 24)
	v.add_child(cols)
	list = VBoxContainer.new()
	list.custom_minimum_size = Vector2(360, 0)
	cols.add_child(list)
	card = VBoxContainer.new()
	card.custom_minimum_size = Vector2(520, 440)
	cols.add_child(card)
	var done: Array = Session.tutorial().completed
	var n := 0
	for l in lessons:
		n += 1
		var b := Ui.button("%s  %d. %s" % ["✓" if done.has(l.id) else "   ", n, l.title])
		b.alignment = HORIZONTAL_ALIGNMENT_LEFT
		b.pressed.connect(_select.bind(l.id))
		list.add_child(b)
	# Suggest the first mission not done.
	var next: String = lessons[0].id
	for l in lessons:
		if not done.has(l.id):
			next = l.id
			break
	_select(next)

	var tips := CheckBox.new()
	tips.text = "Advisor tips in other games"
	tips.tooltip_text = "Explain each rare rule the first time it comes up in an ordinary game"
	tips.button_pressed = Session.tutorial().tips_enabled
	tips.toggled.connect(func(on):
		Session.tutorial().tips_enabled = on
		Session.tutorial().tips_chosen = true
		Session.save_profile())
	v.add_child(tips)

	var buttons := HBoxContainer.new()
	buttons.alignment = BoxContainer.ALIGNMENT_CENTER
	buttons.add_theme_constant_override("separation", 16)
	v.add_child(buttons)
	var glance := Ui.button("Rules at a Glance")
	glance.pressed.connect(_show_glance)
	buttons.add_child(glance)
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
	# The story so far, as the original tells it before the mission.
	var scroll := ScrollContainer.new()
	scroll.size_flags_vertical = Control.SIZE_EXPAND_FILL
	scroll.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	card.add_child(scroll)
	var story := VBoxContainer.new()
	story.add_theme_constant_override("separation", 8)
	scroll.add_child(story)
	for para in l.get("briefing", []):
		var p := Ui.label(para, 15)
		p.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		p.custom_minimum_size = Vector2(500, 0)
		p.add_theme_color_override("font_color", Color("d8cfb8"))
		story.add_child(p)
	var s := Ui.label(l.summary, 16)
	s.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	s.custom_minimum_size = Vector2(500, 0)
	story.add_child(s)
	var h := HBoxContainer.new()
	h.add_theme_constant_override("separation", 12)
	var start := Ui.button("  Start  ")
	start.pressed.connect(func(): _start(id))
	h.add_child(start)
	card.add_child(h)
	start.grab_focus.call_deferred()


func _start(id: String) -> void:
	var err := Session.start_lesson(id)
	if err != "":
		push_error(err)


func _show_glance() -> void:
	var v := _panel()
	var sub := Ui.label("What this game does differently", 18)
	sub.add_theme_color_override("font_color", Ui.PANEL_BORDER)
	sub.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	v.add_child(sub)
	for row in GLANCE:
		var l := Ui.label("•  " + row, 16)
		l.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		l.custom_minimum_size = Vector2(720, 0)
		v.add_child(l)
	var h := HBoxContainer.new()
	h.alignment = BoxContainer.ALIGNMENT_CENTER
	h.add_theme_constant_override("separation", 16)
	var all := Ui.button("  Missions  ")
	all.pressed.connect(_build)
	h.add_child(all)
	var close := Ui.button("Close")
	close.pressed.connect(_close)
	h.add_child(close)
	v.add_child(h)
	all.grab_focus.call_deferred()


func _close() -> void:
	closed.emit()
	queue_free()
