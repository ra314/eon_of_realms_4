extends Control
## Match setup: map, players and civilizations, starting age, victory condition and options.
## Seats are played at this screen (hotseat), by the AI, Claude, a trained checkpoint, or by a
## player on another machine: then the match is hosted online, and they join it with Join Online
## Game (ARCHITECTURE.md §12).

const TutorialMenu := preload("res://frontend/tutorial/tutorial_menu.gd")
const MenuBackground := preload("res://frontend/menu/menu_background.gd")
const AGES := ["Dark", "Feudal", "Castle", "Imperial"]
## [label, config value, library setting key]
const VICTORIES := [
	["Conquest", {"Conquest": null}, "victory_Conquest"],
	["Wonder (15 days)", {"Wonder": {"rounds_required": 15}}, "victory_Wonder"],
	["Time Limit: 25 days", {"TimeLimit": {"rounds": 25}}, "victory_TimeLimit"],
	["Time Limit: 35 days", {"TimeLimit": {"rounds": 35}}, "victory_TimeLimit"],
	["Time Limit: 45 days", {"TimeLimit": {"rounds": 45}}, "victory_TimeLimit"],
]
## Sizes offered for random maps (the original's maps are at most 50 × 50).
const RANDOM_SIZES := [["Small (32 × 32)", 32], ["Medium (50 × 50)", 50], ["Large (75 × 75)", 75], ["Huge (100 × 100)", 100]]
const PREVIEW_COLORS := {
	"PLAINS": Color("56a000"), "DESERT": Color("d4a763"), "MOUNTAIN": Color("6b5a4a"),
	"HILLS": Color("3c7609"), "FOREST": Color("1f5a1a"), "SWAMP": Color("566f46"),
	"OCEAN": Color("107bef"), "RIVER": Color("3f9cff"), "FORD": Color("7fb8ff"),
	"PLAINS_ROAD": Color("9b8b78"), "DESERT_ROAD": Color("e2b87a"), "HILLS_ROAD": Color("9b8b78"),
	"MOUNTAIN_ROAD": Color("9b8b78"), "BRIDGE": Color("7a5230"), "DESERT_HILLS": Color("b98a4a"),
	"DESERT_MOUNTAIN": Color("8a6a4a"), "CHASM": Color("202020"),
}

var maps: PackedStringArray
var map_option: OptionButton
var map_preview: TextureRect
var map_info: Label
var player_count: SpinBox
var player_rows: VBoxContainer
var age_option: OptionButton
var victory_option: OptionButton
var checks := {}
var error_label: Label
var load_menu: PopupMenu
var replay_menu: PopupMenu
## The files `replay_menu` lists, by item id: Session.list_replays() entries.
var _replays: Array = []
var spawn_count := 4
## Each start position's centre on the map, in tiles, for the markers on the preview.
var spawn_anchors: Array[Vector2] = []
## Player i always takes position i on this map (`fixed_positions`): the starts cannot be chosen.
var fixed_positions := false
var spawn_markers: Control
var random_row: VBoxContainer
var random_size: OptionButton
var random_style: OptionButton
var random_roads: CheckBox
## The generated map, when "Random map" is chosen.
var random_map := {}
var random_seed := 0
## Join Online Game: the host's address, and this player's nickname.
var join_row: HBoxContainer
var join_address: LineEdit
var join_name: LineEdit
## The AIs playing behind the menu.
var background: SubViewportContainer
## Seconds until the menu's settings are next compared with the background's.
var _background_check := 0.0


func _ready() -> void:
	Audio.play_menu()
	var bg := TextureRect.new()
	bg.texture = Art.tex("res://Assets/Textures/Menu_Panorama.PNG")
	bg.expand_mode = TextureRect.EXPAND_IGNORE_SIZE
	bg.stretch_mode = TextureRect.STRETCH_KEEP_ASPECT_COVERED
	bg.set_anchors_preset(Control.PRESET_FULL_RECT)
	add_child(bg)
	background = MenuBackground.new()
	add_child(background)

	var center := CenterContainer.new()
	center.set_anchors_preset(Control.PRESET_FULL_RECT)
	add_child(center)
	var panel := PanelContainer.new()
	panel.add_theme_stylebox_override("panel", Ui.panel_style())
	center.add_child(panel)
	var root := VBoxContainer.new()
	root.add_theme_constant_override("separation", 12)
	panel.add_child(root)

	var title := Label.new()
	title.text = "Eon of Realms"
	title.add_theme_font_override("font", Ui.title_font())
	title.add_theme_font_size_override("font_size", 48)
	title.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	root.add_child(title)

	# The first launch suggests the tutorial (TUTORIAL.md §3.3).
	if not Session.tutorial().first_launch_done:
		var banner := HBoxContainer.new()
		banner.alignment = BoxContainer.ALIGNMENT_CENTER
		banner.add_theme_constant_override("separation", 12)
		var hint := Ui.label("New here? Try the tutorial.", 18)
		hint.add_theme_color_override("font_color", Color("ffe7a0"))
		banner.add_child(hint)
		var go := Ui.button("  Start  ")
		go.pressed.connect(func():
			_dismiss_banner(banner)
			_open_tutorial())
		banner.add_child(go)
		var no := Ui.button("Dismiss")
		no.pressed.connect(_dismiss_banner.bind(banner))
		banner.add_child(no)
		root.add_child(banner)

	var cols := HBoxContainer.new()
	cols.add_theme_constant_override("separation", 24)
	root.add_child(cols)

	# Left: map.
	var left := VBoxContainer.new()
	left.custom_minimum_size = Vector2(320, 0)
	cols.add_child(left)
	left.add_child(Ui.heading("Map"))
	map_option = OptionButton.new()
	maps = Session.list_maps()
	map_option.add_item("Random map")
	for m in maps:
		map_option.add_item(m.capitalize())
	map_option.item_selected.connect(_on_map_selected)
	Ui.drop_below(map_option)
	left.add_child(map_option)
	random_row = VBoxContainer.new()
	var shape_row := HBoxContainer.new()
	random_style = OptionButton.new()
	for st in Session.catalog.map_styles:
		random_style.add_item(st.name)
	random_style.item_selected.connect(func(_i): _generate())
	shape_row.add_child(random_style)
	random_size = OptionButton.new()
	for sz in RANDOM_SIZES:
		random_size.add_item(sz[0])
	random_size.select(1)
	random_size.item_selected.connect(func(_i): _generate())
	shape_row.add_child(random_size)
	random_row.add_child(shape_row)
	var option_row := HBoxContainer.new()
	random_roads = CheckBox.new()
	random_roads.text = "Roads"
	random_roads.button_pressed = true
	random_roads.toggled.connect(func(_on): _generate())
	option_row.add_child(random_roads)
	var regen := Ui.button("New Map")
	regen.pressed.connect(func():
		random_seed = randi()
		_generate())
	option_row.add_child(regen)
	random_row.add_child(option_row)
	left.add_child(random_row)
	map_preview = TextureRect.new()
	map_preview.custom_minimum_size = Vector2(320, 320)
	map_preview.expand_mode = TextureRect.EXPAND_IGNORE_SIZE
	map_preview.stretch_mode = TextureRect.STRETCH_KEEP_ASPECT_CENTERED
	map_preview.texture_filter = CanvasItem.TEXTURE_FILTER_NEAREST
	left.add_child(map_preview)
	spawn_markers = Control.new()
	spawn_markers.set_anchors_preset(Control.PRESET_FULL_RECT)
	spawn_markers.mouse_filter = Control.MOUSE_FILTER_IGNORE
	spawn_markers.draw.connect(_draw_spawn_markers)
	spawn_markers.resized.connect(spawn_markers.queue_redraw)
	map_preview.add_child(spawn_markers)
	map_info = Label.new()
	map_info.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	map_info.custom_minimum_size = Vector2(320, 0)
	left.add_child(map_info)

	# Right: players and options.
	var right := VBoxContainer.new()
	right.custom_minimum_size = Vector2(420, 0)
	cols.add_child(right)
	right.add_child(Ui.heading("Players"))
	player_count = SpinBox.new()
	player_count.min_value = 2
	player_count.max_value = 4
	player_count.value = 2
	player_count.prefix = "Players:"
	# A random map is made for its number of players.
	player_count.value_changed.connect(func(_v):
		if _is_random():
			_generate()
		else:
			_rebuild_players())
	right.add_child(player_count)
	player_rows = VBoxContainer.new()
	right.add_child(player_rows)

	right.add_child(Ui.heading("Rules"))
	var grid := GridContainer.new()
	grid.columns = 2
	right.add_child(grid)
	grid.add_child(Ui.label("Starting age"))
	age_option = OptionButton.new()
	for a in AGES:
		age_option.add_item(Ui.age_name(a))
	_describe_choices(age_option, AGES.map(func(a): return "age_" + a))
	grid.add_child(age_option)
	grid.add_child(Ui.label("Victory"))
	victory_option = OptionButton.new()
	for v in VICTORIES:
		victory_option.add_item(v[0])
	_describe_choices(victory_option, VICTORIES.map(func(v): return v[2]))
	grid.add_child(victory_option)

	var opts := GridContainer.new()
	opts.columns = 2
	right.add_child(opts)
	for o in [
		["heroes_enabled", "Heroes", true], ["civ_specials", "Civilization bonuses", true],
		["random_events", "Random events", true], ["fog_of_war", "Fog of war", true],
		["blackmap", "Blackmap", true], ["bonus_units", "Bonus units", false],
		# Restored from the original's cut content (REQUIREMENTS.md §18 #17, #27–#30).
		["garrison_bonus", "Garrison bonus", false,
			"Units on a Tower or Castle get +25% ATK and +1 range; on a Town Center +10% ATK."],
		["building_attacks", "Buildings attack", false,
			"Towers, Castles and Town Centers can fire once a day at an enemy unit within 3 tiles."],
		["tc_walls", "Town Center walls", false,
			"Town Centers can build walls in three levels (Feudal, Castle, Imperial): +25% DEF each for the TC and its town buildings, and only siege can attack a walled TC from range."],
		["hero_conversion", "Joan converts", false,
			"Joan of Arc can try to convert an adjacent enemy unit as her action: 60% chance, 40% against Imperial units. Not Monks, heroes, siege or civilization unique units."],
		["wrap_map", "Wrap map edges", false,
			"The map wraps east to west: leave the left edge and come back on the right."],
	]:
		var c := CheckBox.new()
		c.text = o[1]
		c.button_pressed = o[2]
		var tip: String = o[3] if o.size() > 3 else LibraryView.setting_text(o[0])
		c.tooltip_text = LibraryView.wrap_text(tip)
		opts.add_child(c)
		checks[o[0]] = c
	var tips := CheckBox.new()
	tips.text = "Advisor tips"
	tips.tooltip_text = LibraryView.wrap_text("The advisor explains each rarer rule the first time it comes up, in games with one human player.")
	tips.button_pressed = Session.tutorial().tips_enabled
	tips.toggled.connect(func(on):
		Session.tutorial().tips_enabled = on
		Session.tutorial().tips_chosen = true
		Session.save_profile())
	opts.add_child(tips)

	error_label = Label.new()
	error_label.add_theme_color_override("font_color", Color("ff6b5b"))
	error_label.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	root.add_child(error_label)

	var buttons := HBoxContainer.new()
	buttons.alignment = BoxContainer.ALIGNMENT_CENTER
	buttons.add_theme_constant_override("separation", 16)
	root.add_child(buttons)
	var tutorial := Ui.button("Tutorial")
	tutorial.tooltip_text = "Learn the game, one short lesson at a time"
	tutorial.pressed.connect(_open_tutorial)
	buttons.add_child(tutorial)
	var start := Ui.button("Start Game")
	start.tooltip_text = "Start the match. With an Online player seat, it is hosted online."
	start.pressed.connect(_on_start)
	buttons.add_child(start)
	var join := Ui.button("Join Online Game")
	join.tooltip_text = "Play a seat of a match hosted on another computer"
	buttons.add_child(join)
	var load_button := Ui.button("Load Game")
	load_menu = PopupMenu.new()
	load_button.add_child(load_menu)
	load_button.pressed.connect(_on_load_pressed.bind(load_button))
	buttons.add_child(load_button)
	var replay_button := Ui.button("Watch Replay")
	replay_button.tooltip_text = "Watch a saved or autosaved match from above, with nothing hidden"
	replay_menu = PopupMenu.new()
	replay_menu.id_pressed.connect(_on_replay_chosen)
	replay_button.add_child(replay_menu)
	replay_button.pressed.connect(_on_replay_pressed.bind(replay_button))
	buttons.add_child(replay_button)
	var library := Ui.button("Great Library")
	library.pressed.connect(func(): add_child(LibraryView.make()))
	buttons.add_child(library)
	var settings := Ui.button("Settings")
	settings.tooltip_text = "Music and sound effects volume, and how fast computer players' turns play out"
	settings.pressed.connect(_open_settings.bind(settings))
	buttons.add_child(settings)
	var quit := Ui.button("Quit")
	quit.pressed.connect(func(): get_tree().quit())
	buttons.add_child(quit)
	root.add_child(_join_row())
	join.pressed.connect(func():
		join_row.visible = not join_row.visible
		if join_row.visible:
			join_address.grab_focus())

	random_seed = randi()
	map_option.select(maps.find("arabia") + 1)
	_on_map_selected(map_option.selected)
	if Session.open_tutorial:
		Session.open_tutorial = false
		_open_tutorial()
	else:
		(func(): if start.is_inside_tree(): start.grab_focus()).call_deferred()


## The volume sliders in a popup over the menu; a click outside it or Escape closes it.
func _open_settings(button: Button) -> void:
	var popup := PopupPanel.new()
	var style := Ui.panel_style()
	style.bg_color.a = 1.0
	popup.add_theme_stylebox_override("panel", style)
	var v := VBoxContainer.new()
	v.custom_minimum_size = Vector2(420, 0)
	v.add_theme_constant_override("separation", 10)
	v.add_child(Ui.heading("Settings"))
	Audio.add_volume_sliders(v)
	var speed_row := HBoxContainer.new()
	speed_row.add_theme_constant_override("separation", 12)
	var speed_label := Ui.label("AI animation speed", 16)
	speed_label.custom_minimum_size = Vector2(130, 0)
	speed_row.add_child(speed_label)
	var speed := Session.ai_speed_option()
	speed.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	speed_row.add_child(speed)
	v.add_child(speed_row)
	var done := Ui.button("Done")
	done.pressed.connect(popup.hide)
	v.add_child(done)
	popup.add_child(v)
	popup.popup_hide.connect(func():
		popup.queue_free()
		if button.is_inside_tree():
			button.grab_focus())
	add_child(popup)
	popup.popup_centered()
	done.grab_focus.call_deferred()


func _open_tutorial() -> void:
	add_child(TutorialMenu.make())


func _dismiss_banner(banner: Control) -> void:
	Session.tutorial().first_launch_done = true
	Session.save_profile()
	banner.queue_free()


## Tooltips from the library for an option list's items and for the button itself, which shows
## the selected item's. `keys` are setting keys, or civ ids when `civs` is set.
func _describe_choices(option: OptionButton, keys: Array, civs := false) -> void:
	var text := func(i: int) -> String:
		var t := LibraryView.civ_bonuses(keys[i]) if civs else LibraryView.setting_text(keys[i])
		return LibraryView.wrap_text(t)
	for i in keys.size():
		option.set_item_tooltip(i, text.call(i))
	option.item_selected.connect(func(i): option.tooltip_text = text.call(i))
	option.tooltip_text = text.call(max(option.selected, 0))


func _is_random() -> bool:
	return map_option.selected == 0


func _on_map_selected(index: int) -> void:
	random_row.visible = index == 0
	if index == 0:
		_generate()
	else:
		_show_map(Session.map_text(maps[index - 1]))


func _generate() -> void:
	var side: int = RANDOM_SIZES[random_size.selected][1]
	var style: String = Session.catalog.map_styles[random_style.selected].id
	random_map = Session.generate_map(random_seed, side, side, int(player_count.value), style,
		random_roads.button_pressed)
	if not random_map.ok:
		map_info.text = "Cannot make this map: " + str(random_map.error)
		return
	_show_map(random_map.text)


func _show_map(text: String) -> void:
	var data = JSON.parse_string(text)
	if not data is Dictionary:
		map_info.text = "Cannot read this map."
		return
	var rows: Array = data.game_map
	var h := rows.size()
	var w: int = rows[0].size()
	var img := Image.create(w, h, false, Image.FORMAT_RGB8)
	for y in h:
		for x in w:
			img.set_pixel(x, y, PREVIEW_COLORS.get(rows[y][x], Color.BLACK))
	map_preview.texture = ImageTexture.create_from_image(img)
	spawn_count = data.spawn_positions.size()
	fixed_positions = data.get("fixed_positions", false)
	spawn_anchors.clear()
	for spawn in data.spawn_positions:
		# The centre of the bounding box of the position's tiles, as the engine pairs them.
		var lo := Vector2(INF, INF)
		var hi := -lo
		for key in spawn:
			var xy: PackedStringArray = key.trim_prefix("(").trim_suffix(")").split(",")
			var t := Vector2(float(xy[0]), float(xy[1]))
			lo = lo.min(t)
			hi = hi.max(t)
		spawn_anchors.append((lo + hi) / 2.0 + Vector2(0.5, 0.5))
	map_info.text = "%s\n%d × %d, %d starting positions" % [data.description, w, h, spawn_count]
	player_count.max_value = 4 if _is_random() else min(4, spawn_count)
	# Another map's positions mean nothing here.
	_rebuild_players(false)


## Seat controllers: a person, the AI at a difficulty (REQUIREMENTS.md §13.3), Claude, or a
## person on another machine.
## Each entry's second field is the AI difficulty, null for every entry that is not the AI.
const CONTROLLERS := [["Human", null], ["Online player", null], ["AI Easy", "Easy"], ["AI Medium", "Medium"], ["AI Hard", "Hard"], ["Claude", null]]
## The CONTROLLERS entry for a seat played on another machine, which joins this match online.
const ONLINE := 1
## The CONTROLLERS entry a new AI seat starts on.
const AI_MEDIUM := 3
## The CONTROLLERS entry for a seat Claude plays through Claude Code (ARCHITECTURE.md §14.13): a
## human seat to the engine, served to Claude Code while the match runs.
const CLAUDE := 5
## This game's own AIs carry the "-Eon" suffix; the plain names are the original DS AIs ported
## from the ROM (aok-engine/src/ai/ds). New entries go at the end: saved setups store the index.
const PERSONALITIES := [["Ave-Eon (balanced)", "Ave"], ["Attila-Eon (aggressive)", "Attila"], ["Turtle-Eon (defensive)", "Turtle"], ["Boomer (economic)", "Boomer"], ["Ave (DS original)", "DsAve"], ["Attila (DS original)", "DsAttila"], ["Turtle (DS original)", "DsTurtle"]]
## AI cheat presets: [label, income bonus, unit cap bonus] (REQUIREMENTS.md §13.3).
const CHEATS := [["No cheats", 0, 0], ["Cheats: mild", 50, 2], ["Cheats: strong", 150, 5], ["Cheats: brutal", 300, 10]]


func _rebuild_players(keep_starts := true) -> void:
	var old := []
	for row in player_rows.get_children():
		old.append([row.get_child(1).selected, row.get_child(2).selected,
			row.get_child(3).selected, row.get_child(4).selected, row.get_child(5).selected,
			row.get_child(6).get_selected_metadata(), row.get_child(7).text])
		row.queue_free()
	# The nicknames typed last time, by seat.
	var last_names: Array = Session.profile.get("names", [])
	for i in int(player_count.value):
		var row := HBoxContainer.new()
		var swatch := ColorRect.new()
		swatch.color = Art.player_color(i)
		swatch.custom_minimum_size = Vector2(24, 24)
		row.add_child(swatch)
		var civ := OptionButton.new()
		for c in Session.catalog.civs:
			civ.add_item(c.name)
		_describe_choices(civ, Session.catalog.civs.map(func(c): return c.id), true)
		civ.select(old[i][0] if i < old.size() else i % civ.item_count)
		civ.item_selected.emit(civ.selected)
		civ.custom_minimum_size = Vector2(180, 0)
		row.add_child(civ)
		var team := OptionButton.new()
		team.add_item("No team")
		for t in range(1, 5):
			team.add_item("Team %d" % t)
		team.select(old[i][1] if i < old.size() else 0)
		row.add_child(team)
		# Seat 1 is a person by default, the others the AI.
		var controller := _options(CONTROLLERS, 0)
		controller.set_item_tooltip(CLAUDE, LibraryView.wrap_text(
			"Claude plays this seat through Claude Code. Start the match, then run claude in the project folder and type /play."))
		controller.set_item_tooltip(ONLINE, LibraryView.wrap_text(
			"A person on another computer plays this seat. Starting the match hosts it online: they choose Join Online Game and enter this computer's address."))
		_add_rl_models(controller, i)
		var was: int = old[i][2] if i < old.size() else (0 if i == 0 else AI_MEDIUM)
		controller.select(was if was < controller.item_count else AI_MEDIUM)
		row.add_child(controller)
		var personality := _options(PERSONALITIES, old[i][3] if i < old.size() else 0)
		row.add_child(personality)
		var cheats := _options(CHEATS, old[i][4] if i < old.size() else 0)
		row.add_child(cheats)
		var ai_only := func(_index := 0):
			var ai := _is_ai(controller.selected)
			personality.disabled = not ai
			cheats.disabled = not ai
		controller.item_selected.connect(ai_only)
		ai_only.call()
		row.add_child(_start_option(i, old[i][5] if keep_starts and i < old.size() else null))
		var nick := LineEdit.new()
		nick.placeholder_text = "Player %d" % (i + 1)
		nick.max_length = Session.MAX_NAME_CHARS
		nick.custom_minimum_size = Vector2(150, 0)
		nick.tooltip_text = LibraryView.wrap_text(
			"This seat's nickname, shown instead of \"Player %d\". Leave it empty for the number. A person joining online names their own seat." % (i + 1))
		nick.text = old[i][6] if i < old.size() else (str(last_names[i]) if i < last_names.size() else "")
		row.add_child(nick)
		player_rows.add_child(row)
	spawn_markers.queue_redraw()


## Seat `seat`'s start position choice: drawn at random, or one of the map's positions, numbered
## as on the preview. Metadata: the position index, or null for random. Picking a position
## another seat holds sets that seat back to random.
func _start_option(seat: int, was) -> OptionButton:
	var o := OptionButton.new()
	if fixed_positions:
		o.add_item("Start %d" % (seat + 1))
		o.set_item_metadata(0, null)
		o.disabled = true
		o.tooltip_text = "On this map each player has a fixed start."
		return o
	o.add_item("Start: random")
	o.set_item_metadata(0, null)
	for p in spawn_count:
		o.add_item("Start %d" % (p + 1))
		o.set_item_metadata(p + 1, p)
	o.tooltip_text = "Where this player starts: the numbered markers on the map."
	o.select(was + 1 if was != null and was < spawn_count else 0)
	o.item_selected.connect(func(k: int):
		if k > 0:
			for row in player_rows.get_children():
				var other: OptionButton = row.get_child(6)
				if other != o and other.selected == k:
					other.select(0)
		spawn_markers.queue_redraw())
	return o


## The seat holding each start position (index → seat), from the seats' choices.
func _spawn_owners() -> Dictionary:
	var owners := {}
	var i := 0
	for row in player_rows.get_children():
		if row.is_queued_for_deletion():
			continue
		if fixed_positions:
			owners[i] = i
		else:
			var p = row.get_child(6).get_selected_metadata()
			if p != null:
				owners[p] = i
		i += 1
	return owners


## Numbered markers on the preview at each start position, filled with the colour of the seat that
## chose it.
func _draw_spawn_markers() -> void:
	var tex := map_preview.texture
	if tex == null or spawn_anchors.is_empty():
		return
	var tex_size := Vector2(tex.get_size())
	var area := spawn_markers.size
	var zoom: float = min(area.x / tex_size.x, area.y / tex_size.y)
	var origin := (area - tex_size * zoom) / 2.0
	var owners := _spawn_owners()
	var font := spawn_markers.get_theme_default_font()
	var radius := 11.0
	for p in spawn_anchors.size():
		var c: Vector2 = origin + spawn_anchors[p] * zoom
		var fill := Art.player_color(owners[p]) if owners.has(p) else Color(0, 0, 0, 0.65)
		spawn_markers.draw_circle(c, radius, fill)
		spawn_markers.draw_arc(c, radius, 0, TAU, 32, Color.WHITE, 2.0, true)
		var text := str(p + 1)
		var font_size := 15
		var w := font.get_string_size(text, HORIZONTAL_ALIGNMENT_LEFT, -1, font_size)
		spawn_markers.draw_string_outline(font, c + Vector2(-w.x / 2.0, font_size * 0.35), text,
			HORIZONTAL_ALIGNMENT_LEFT, -1, font_size, 3, Color.BLACK)
		spawn_markers.draw_string(font, c + Vector2(-w.x / 2.0, font_size * 0.35), text,
			HORIZONTAL_ALIGNMENT_LEFT, -1, font_size, Color.WHITE)


## The trained checkpoints for this map and seat (ARCHITECTURE.md §14.14), after CONTROLLERS: each
## item's metadata is its index in `Session.rl_models`.
func _add_rl_models(controller: OptionButton, seat: int) -> void:
	if _is_random():
		return
	for m in Session.rl_models_for(maps[map_option.selected - 1], seat, int(player_count.value)):
		controller.add_item(Session.rl_label(m))
		var k := controller.item_count - 1
		controller.set_item_metadata(k, m)
		var rated := "this map's benchmark" if Session.rl_models[m].has("map") \
			else "full 1v1 games on the original maps"
		controller.set_item_tooltip(k, LibraryView.wrap_text(
			"A bundled neural network plays this seat (native multi-threaded Rust on desktop, WebGPU in the browser). Its Elo is on %s against the scripted AIs (Ave on AI Hard is 1500)." % rated))


## Whether controller item `k` is the scripted AI (not a person, Claude or a checkpoint).
static func is_ai(k: int) -> bool:
	return k < CONTROLLERS.size() and CONTROLLERS[k][1] != null


func _is_ai(k: int) -> bool:
	return is_ai(k)


func _options(items: Array, selected: int) -> OptionButton:
	var o := OptionButton.new()
	for it in items:
		o.add_item(it[0])
	o.select(selected)
	return o


func _config() -> Dictionary:
	var players := []
	for row in player_rows.get_children():
		if row.is_queued_for_deletion():
			continue
		var controller: int = row.get_child(3).selected
		var ai := _is_ai(controller)
		var cheats: Array = CHEATS[row.get_child(5).selected] if ai else CHEATS[0]
		players.append({
			"civ": Session.catalog.civs[row.get_child(1).selected].id,
			"is_ai": ai,
			"personality": PERSONALITIES[row.get_child(4).selected][1] if ai else null,
			"difficulty": CONTROLLERS[controller][1] if ai else null,
			"ai_cheats": {"income_bonus": cheats[1], "unit_cap_bonus": cheats[2]},
			"team": row.get_child(2).selected,
			"start_position": null if fixed_positions else row.get_child(6).get_selected_metadata(),
		})
	var seed := randi()
	var config := {
		"match_id": seed,
		"seed": seed,
		"mode": "Hotseat",
		"map_id": null if _is_random() else maps[map_option.selected - 1],
		"map_seed": random_seed if _is_random() else 0,
		"player_configs": players,
		"starting_age": AGES[age_option.selected],
		"victory_condition": VICTORIES[victory_option.selected][1],
		"experiments": [],
	}
	for k in checks:
		config[k] = checks[k].button_pressed
	# serde writes a unit variant as a bare string.
	if config.victory_condition.has("Conquest"):
		config.victory_condition = "Conquest"
	return config


## Each seat's nickname ("" for none), by player index.
func _names() -> Array:
	var out := []
	for row in player_rows.get_children():
		if not row.is_queued_for_deletion():
			out.append(Session.clean_name(row.get_child(7).text))
	return out


## The player indices of the seats Claude plays.
func _claude_seats() -> Array:
	var out := []
	var i := 0
	for row in player_rows.get_children():
		if row.is_queued_for_deletion():
			continue
		if row.get_child(3).selected == CLAUDE:
			out.append(i)
		i += 1
	return out


## The player indices of the seats played on other machines.
func _online_seats() -> Array:
	var out := []
	var i := 0
	for row in player_rows.get_children():
		if row.is_queued_for_deletion():
			continue
		if row.get_child(3).selected == ONLINE:
			out.append(i)
		i += 1
	return out


## The seats checkpoints play: [{player, model}].
func _rl_seats() -> Array:
	var out := []
	var i := 0
	for row in player_rows.get_children():
		if row.is_queued_for_deletion():
			continue
		var c: OptionButton = row.get_child(3)
		if c.selected >= CONTROLLERS.size():
			var m := int(c.get_item_metadata(c.selected))
			out.append({"player": i, "model": m,
				"max_rounds": Session.rl_max_rounds(m, maps[map_option.selected - 1])})
		i += 1
	return out


## Twice a second: the background plays what the menu has selected (it starts over when that
## changes).
func _process(delta: float) -> void:
	if background == null:
		return
	_background_check -= delta
	if _background_check > 0.0:
		return
	_background_check = 0.5
	if _is_random():
		if random_map.get("ok", false):
			background.play(_config(), random_map.id, random_map.text)
	elif map_option.selected > 0:
		var id := maps[map_option.selected - 1]
		background.play(_config(), id, Session.map_text(id))


func _on_start() -> void:
	var names := _names()
	Session.profile["names"] = names
	Session.save_profile()
	if _is_random():
		if not random_map.get("ok", false):
			error_label.text = "Choose another random map."
			return
		error_label.text = Session.start_match(_config(), random_map.id, random_map.text,
			_claude_seats(), [], _online_seats(), names)
	else:
		error_label.text = Session.start_match(_config(), maps[map_option.selected - 1], "",
			_claude_seats(), _rl_seats(), _online_seats(), names)


func _on_load_pressed(button: Button) -> void:
	if not Session.fill_load_menu(load_menu, func(err): error_label.text = err):
		error_label.text = "There are no saved games."
		return
	load_menu.position = Vector2i(button.get_screen_position() + Vector2(0, button.size.y))
	load_menu.popup()


func _on_replay_pressed(button: Button) -> void:
	replay_menu.clear()
	_replays = Session.list_replays()
	if _replays.is_empty():
		error_label.text = "There are no saved or autosaved games to watch."
		return
	for i in _replays.size():
		var r: Dictionary = _replays[i]
		replay_menu.add_item(str(r.name), i)
	replay_menu.max_size = Vector2i(16384, 600)
	replay_menu.position = Vector2i(button.get_screen_position() + Vector2(0, button.size.y))
	replay_menu.popup()


func _on_replay_chosen(id: int) -> void:
	error_label.text = Session.open_replay(_replays[id].path, _replays[id].name)


## Join Online Game's row, hidden until asked for: the host's address. The last address is
## kept in the profile.
func _join_row() -> HBoxContainer:
	join_row = HBoxContainer.new()
	join_row.alignment = BoxContainer.ALIGNMENT_CENTER
	join_row.add_theme_constant_override("separation", 8)
	join_row.visible = false
	join_row.add_child(Ui.label("Host address"))
	join_address = LineEdit.new()
	join_address.placeholder_text = "e.g. 192.168.1.20"
	join_address.custom_minimum_size = Vector2(220, 0)
	join_address.text = str(Session.profile.get("online", {}).get("address", ""))
	join_row.add_child(join_address)
	join_row.add_child(Ui.label("Your name"))
	join_name = LineEdit.new()
	join_name.placeholder_text = "optional"
	join_name.max_length = Session.MAX_NAME_CHARS
	join_name.custom_minimum_size = Vector2(160, 0)
	join_name.text = str(Session.profile.get("online", {}).get("name", ""))
	join_row.add_child(join_name)
	join_name.text_submitted.connect(func(_t): _on_join())
	var go := Ui.button("Join")
	go.tooltip_text = "Connects to port %d on the host" % Session.engine.net_port()
	go.pressed.connect(_on_join)
	join_row.add_child(go)
	join_address.text_submitted.connect(func(_t): _on_join())
	return join_row


func _on_join() -> void:
	var address := join_address.text.strip_edges()
	if address == "":
		error_label.text = "Enter the host's address."
		return
	var name := Session.clean_name(join_name.text)
	Session.profile["online"] = {"address": address, "name": name}
	Session.save_profile()
	error_label.text = "Connecting to %s…" % address
	# Let the line show before the connection attempt holds the screen.
	await get_tree().process_frame
	await get_tree().process_frame
	error_label.text = Session.join_online(address, name)
