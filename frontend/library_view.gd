class_name LibraryView
extends ColorRect
## The Great Library: the original's encyclopedia (units, buildings, technologies,
## civilizations, heroes, ages, great conquests and essays), plus pages listing the special
## abilities and hero powers. Opened at a page from the HUD, the game menu or the setup menu.
## Also the lookups the rest of the frontend uses for descriptions and tooltips.

signal closed

const SECTIONS := [
	["Units", "Units"], ["Buildings", "Buildings"], ["Technologies", "Technologies"],
	["Civilizations", "Civilizations"], ["Heroes", "Heroes"], ["Ages", "Ages"],
	["GreatConquests", "Great Conquests"], ["Miscellaneous", "Miscellaneous"],
]
const ABILITIES_PAGE := "ABILITIES"
const POWERS_PAGE := "HERO_POWERS"
const TOOLTIP_WIDTH := 60

static var _pages := {}

var tree: Tree
var title_label: Label
var images: HFlowContainer
var text: RichTextLabel
var _items := {}


## Page id -> {title, section, body (BBCode)}. Built once from the catalog.
static func pages() -> Dictionary:
	if _pages.is_empty():
		_build_pages()
	return _pages


static func lib() -> Dictionary:
	return Session.catalog.library


## The page for a unit kind, building kind, tech id, civ id or age, or "" if there is none.
static func unit_page(kind: String) -> String:
	return lib().units.get(kind, "")


static func building_page(kind: String) -> String:
	return lib().buildings.get(kind, "")


static func tech_page(id: String) -> String:
	var t = lib().techs.get(id)
	if t == null:
		return ""
	return t.article if t.article != null else "tech:" + id


static func civ_page(id: String) -> String:
	var c = lib().civs.get(id)
	return c.article if c != null else ""


static func age_page(age: String) -> String:
	var a = lib().ages.get(age)
	return a.article if a != null else ""


static func ability_name(id: String) -> String:
	var a = lib().abilities.get(id)
	return a.name if a != null else id.capitalize()


static func ability_text(id: String) -> String:
	var a = lib().abilities.get(id)
	return a.text if a != null else ""


static func hero_power_text(name: String) -> String:
	return lib().hero_powers.get(name, "")


static func setting_text(key: String) -> String:
	return lib().settings.get(key, "")


## One line each for the income bonus, discounts and premiums.
static func civ_bonuses(id: String) -> String:
	var c = lib().civs.get(id)
	return c.bonuses.replace("; ", "\n") if c != null else ""


static func age_quote(age: String) -> String:
	var a = lib().ages.get(age)
	return a.quote if a != null and a.quote != null else ""


## A tech's tooltip: its effect, then its short history.
static func tech_tooltip(id: String) -> String:
	var t = lib().techs.get(id)
	if t == null:
		return ""
	return wrap_text(t.effect) + "\n\n" + wrap_text(t.blurb)


## The opening sentences of a page, up to about `limit` characters, for a tooltip.
static func page_excerpt(id: String, limit := 260) -> String:
	var a = _article(id)
	if a == null:
		return ""
	for p in a.paragraphs:
		if p.begins_with("# "):
			continue
		var out := ""
		for sentence in p.split(". "):
			if out != "" and out.length() + sentence.length() > limit:
				return wrap_text(out + " ...")
			out = sentence if out == "" else out + ". " + sentence
		return wrap_text(out)
	return ""


## Word-wraps `s` for a tooltip, which does not wrap on its own, keeping its line breaks.
static func wrap_text(s: String, width := TOOLTIP_WIDTH) -> String:
	var lines := PackedStringArray()
	for para in s.split("\n"):
		var line := ""
		for word in para.split(" ", false):
			if line != "" and line.length() + 1 + word.length() > width:
				lines.append(line)
				line = word
			else:
				line = word if line == "" else line + " " + word
		lines.append(line)
	return "\n".join(lines)


static func _article(id: String):
	for a in lib().articles:
		if a.id == id:
			return a
	return null


static func _esc(s: String) -> String:
	return s.replace("[", "[lb]")


static func _heading(s: String, size := 18) -> String:
	return "[font_size=%d][color=#c8a060][b]%s[/b][/color][/font_size]" % [size, _esc(s)]


static func _dim(s: String) -> String:
	return "[color=#bfb8a6]%s[/color]" % _esc(s)


static func _paragraphs(list: Array) -> String:
	var out := PackedStringArray()
	for p in list:
		out.append(_heading(p.substr(2), 17) if p.begins_with("# ") else _esc(p))
	return "\n\n".join(out)


static func _build_pages() -> void:
	var l := lib()
	# What each article is the page of, to show the game's own text above the history.
	var extras := {}
	for id in l.techs:
		var t = l.techs[id]
		var key: String = t.article if t.article != null else "tech:" + id
		extras[key] = "[b]Effect:[/b] %s\n\n%s" % [_esc(t.effect), _dim(t.blurb)]
	for id in l.civs:
		extras[l.civs[id].article] = "[b]%s[/b]" % _esc(civ_bonuses(id))
	for age in l.ages:
		var q = l.ages[age].quote
		if q != null:
			extras[l.ages[age].article] = "[i]%s[/i]" % _esc(q)
	# Base costs, the earliest unit of a page first.
	var kinds: Array = l.units.keys()
	var first_age := func(k):
		var u = Session.units_by_kind.get(k)
		return Ui.age_number(u.ages[0]) if u != null and not u.ages.is_empty() else 0
	kinds.sort_custom(func(a, b): return first_age.call(a) < first_age.call(b))
	for kind in kinds:
		var page: String = l.units[kind]
		extras[page] = _join_extra(extras.get(page, ""), _unit_cost_line(kind))
	for kind in l.buildings:
		var page: String = l.buildings[kind]
		extras[page] = _join_extra(extras.get(page, ""), _building_cost_line(kind))
	for a in l.articles:
		var body := ""
		if extras.has(a.id):
			body = extras[a.id] + "\n\n"
		_pages[a.id] = {"title": a.title, "section": a.section, "body": body + _paragraphs(a.paragraphs)}
	for id in l.techs:
		if l.techs[id].article == null:
			_pages["tech:" + id] = {"title": Ui.pretty(id), "section": "Technologies", "body": extras["tech:" + id]}
	var abilities := PackedStringArray()
	for id in l.abilities:
		abilities.append("[b]%s[/b]\n%s" % [_esc(l.abilities[id].name), _esc(l.abilities[id].text)])
	_pages[ABILITIES_PAGE] = {"title": "Special Abilities", "section": "Miscellaneous", "body": "\n\n".join(abilities)}
	var powers := PackedStringArray()
	for civ in Session.catalog.civs:
		var hero := ""
		for u in Session.catalog.units:
			if u.is_hero and u.civ_exclusive == civ.id:
				var page: String = l.units.get(u.kind, "")
				hero = _pages[page].title if _pages.has(page) else Ui.pretty(u.kind)
		powers.append(_heading("%s (%s)" % [hero, civ.name], 17))
		for p in Session.catalog.hero_powers.get(civ.id, []):
			powers.append("[b]%s[/b]\n%s" % [_esc(p.name), _esc(l.hero_powers.get(p.name, ""))])
	_pages[POWERS_PAGE] = {"title": "Hero Powers", "section": "Heroes", "body": "\n\n".join(powers)}


static func _join_extra(a: String, b: String) -> String:
	return b if a == "" else (a if b == "" else a + "\n" + b)


## "105 food, 45 gold".
static func cost_text(food: int, gold: int) -> String:
	var parts := PackedStringArray()
	if food > 0:
		parts.append("%d food" % food)
	if gold > 0:
		parts.append("%d gold" % gold)
	return ", ".join(parts) if not parts.is_empty() else "free"


## A unit's base cost (before civilization bonuses and technologies) and vision, for its
## library page; a hero's respawn cost by age.
static func _unit_cost_line(kind: String) -> String:
	var u = Session.units_by_kind.get(kind)
	if u == null:
		return ""
	var name := Ui.pretty(kind)
	if u.is_hero:
		var article = _article(lib().units.get(kind, ""))
		if article != null:
			name = article.title
		for c in Session.catalog.civs:
			if c.id == u.civ_exclusive:
				var ages := PackedStringArray()
				# Dark and Feudal costs are never used: the hero arrives in the Castle Age.
				for age in ["Castle", "Imperial"]:
					var cost = c.get("hero_costs", {}).get(age)
					if cost != null:
						ages.append("%s %s" % [Ui.age_name(age), cost_text(int(cost[0]), int(cost[1]))])
				return "[b]%s[/b]: respawn %s · vision %d" % [_esc(name), _esc("; ".join(ages)), int(u.sight)]
		return ""
	return "[b]%s[/b]: base cost %s · vision %d" % [_esc(name),
		cost_text(int(u.cost_food), int(u.cost_gold)), int(u.sight)]


static func _building_cost_line(kind: String) -> String:
	var b = Session.buildings_by_kind.get(kind)
	if b == null:
		return ""
	return "[b]%s[/b]: base cost %s · vision %d" % [_esc(Ui.pretty(kind)),
		cost_text(int(b.cost_food), int(b.cost_gold)), int(b.sight)]


## Pictures for a page, as [texture, caption] pairs: each unit the article covers, in its
## civ's style (Briton for units every civ has); a building in the three styles; a
## civilization's hero.
static func page_images(id: String) -> Array:
	var l := lib()
	var out := []
	var units := []
	for u in Session.catalog.units:
		if l.units.get(u.kind) == id and not Art.UNIT_FALLBACK.has(u.kind):
			units.append(u)
	for c in Session.catalog.civs:
		if l.civs.has(c.id) and l.civs[c.id].article == id:
			units.append_array(Session.catalog.units.filter(
				func(u): return u.is_hero and u.civ_exclusive == c.id))
	var age_index := func(u): return ["Dark", "Feudal", "Castle", "Imperial"].find(u.ages[0])
	units.sort_custom(func(a, b): return age_index.call(a) < age_index.call(b))
	for u in units:
		var civ: String = u.civ_exclusive if u.civ_exclusive != null else "BRITONS"
		var name := Ui.pretty(u.kind)
		if u.is_hero and _pages.has(l.units.get(u.kind, "")):
			name = _pages[l.units[u.kind]].title
		out.append([Art.unit_texture(u.kind, civ), name])
	for kind in l.buildings:
		if l.buildings[kind] != id:
			continue
		var seen := []
		for style in [["BRITONS", "Britons, Franks"], ["MONGOLS", "Mongols, Saracens"], ["JAPANESE", "Japanese"]]:
			var t := Art.building_texture(kind, style[0], true)
			if t != null and not seen.has(t):
				seen.append(t)
				out.append([t, style[1]])
		if seen.size() == 1:
			out[-1][1] = ""
	return out.filter(func(i): return i[0] != null)


## A full-screen library, open at `page` (a page id) or at the library's opening.
static func make(page := "") -> LibraryView:
	var v := LibraryView.new()
	v._build()
	v.open(page)
	return v


func _build() -> void:
	color = Color(0.05, 0.03, 0.01, 0.7)
	set_anchors_preset(Control.PRESET_FULL_RECT)
	mouse_filter = Control.MOUSE_FILTER_STOP
	var margin := MarginContainer.new()
	margin.set_anchors_preset(Control.PRESET_FULL_RECT)
	for side in ["left", "right", "top", "bottom"]:
		margin.add_theme_constant_override("margin_" + side, 48)
	add_child(margin)
	var panel := PanelContainer.new()
	panel.add_theme_stylebox_override("panel", Ui.panel_style())
	margin.add_child(panel)
	var v := VBoxContainer.new()
	v.add_theme_constant_override("separation", 10)
	panel.add_child(v)
	var head := HBoxContainer.new()
	var title := Ui.heading("The Great Library")
	title.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	head.add_child(title)
	var close := Ui.button("  Close  ")
	close.pressed.connect(_close)
	head.add_child(close)
	v.add_child(head)
	var body := HSplitContainer.new()
	body.size_flags_vertical = Control.SIZE_EXPAND_FILL
	v.add_child(body)
	tree = Tree.new()
	tree.hide_root = true
	tree.custom_minimum_size = Vector2(320, 0)
	tree.item_selected.connect(_on_selected)
	body.add_child(tree)
	var page := VBoxContainer.new()
	page.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	page.add_theme_constant_override("separation", 12)
	body.add_child(page)
	title_label = Ui.heading("")
	title_label.add_theme_font_size_override("font_size", 28)
	page.add_child(title_label)
	images = HFlowContainer.new()
	images.add_theme_constant_override("h_separation", 16)
	page.add_child(images)
	text = RichTextLabel.new()
	text.bbcode_enabled = true
	text.size_flags_vertical = Control.SIZE_EXPAND_FILL
	text.add_theme_font_size_override("normal_font_size", 16)
	text.add_theme_font_size_override("bold_font_size", 16)
	text.add_theme_font_size_override("italics_font_size", 16)
	page.add_child(text)
	_fill_tree()
	close.grab_focus.call_deferred()


func _fill_tree() -> void:
	var root := tree.create_item()
	var by_section := {}
	for id in pages():
		var p: Dictionary = pages()[id]
		by_section.get_or_add(p.section, []).append(id)
	for s in SECTIONS:
		var sec := tree.create_item(root)
		sec.set_text(0, s[1])
		sec.set_metadata(0, "section:" + s[0])
		sec.collapsed = true
		_items["section:" + s[0]] = sec
		var ids: Array = by_section.get(s[0], [])
		ids.sort_custom(func(a, b): return pages()[a].title < pages()[b].title)
		for id in ids:
			var it := tree.create_item(sec)
			it.set_text(0, pages()[id].title)
			it.set_metadata(0, id)
			_items[id] = it


## Shows `page`, or the library's opening when it is "" or unknown.
func open(page: String) -> void:
	var it: TreeItem = _items.get(page)
	if it == null:
		_show_intro()
		return
	var parent := it.get_parent()
	if parent != null and parent != tree.get_root():
		parent.collapsed = false
	it.select(0)
	tree.scroll_to_item(it, true)


func _show_intro() -> void:
	var out := PackedStringArray()
	for s in SECTIONS:
		out.append(_heading(s[1]) + "\n" + _esc(lib().sections.get(s[0], "")))
	_show("The Great Library", [], "\n\n".join(out))


func _show(title: String, pictures: Array, body: String) -> void:
	title_label.text = title
	for c in images.get_children():
		c.queue_free()
	for p in pictures:
		var v := VBoxContainer.new()
		var t := TextureRect.new()
		t.texture = p[0]
		t.custom_minimum_size = Vector2(112, 112)
		t.expand_mode = TextureRect.EXPAND_IGNORE_SIZE
		t.stretch_mode = TextureRect.STRETCH_KEEP_ASPECT_CENTERED
		v.add_child(t)
		if p[1] != "":
			var c := Ui.label(p[1], 13)
			c.add_theme_color_override("font_color", Ui.TEXT_DIM)
			c.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
			c.custom_minimum_size.x = 112
			c.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
			v.add_child(c)
		images.add_child(v)
	images.visible = not pictures.is_empty()
	text.text = body
	text.scroll_to_line(0)


func _on_selected() -> void:
	var id: String = tree.get_selected().get_metadata(0)
	if id.begins_with("section:"):
		var s := id.substr(8)
		var item := tree.get_selected()
		item.collapsed = false
		var names := PackedStringArray()
		for c in item.get_children():
			names.append(c.get_text(0))
		_show(item.get_text(0), [], "%s\n\n%s" % [_esc(lib().sections.get(s, "")), _dim(", ".join(names))])
	else:
		var p: Dictionary = pages()[id]
		_show(p.title, page_images(id), p.body)


func _unhandled_input(event: InputEvent) -> void:
	if event.is_action_pressed("ui_cancel"):
		get_viewport().set_input_as_handled()
		_close()


func _close() -> void:
	closed.emit()
	queue_free()
