extends SubViewportContainer
## Behind the main menu: a live match of scripted AIs on the map and number of players chosen in
## the menu, at three commands a second, with the camera drifting slowly over the map. Every
## seat is a Hard AI with a random personality (Ave, Turtle or Attila) and civilization; Dark
## Age, Conquest, no heroes, no Blackmap or Fog of War. A new match starts when one ends (or
## runs past MAX_ROUNDS) and whenever the menu's map or player count changes.
##
## It has its own GameEngine, apart from Session.engine, and a SubViewport of its own, so its
## camera leaves the menu alone. The panorama behind it shows if a match cannot be set up.

const TerrainLayer := preload("res://frontend/game/terrain_layer.gd")
const Board := preload("res://frontend/game/board.gd")
const T := Art.TILE
## Seconds between AI commands: three a second.
const STEP := 1.0 / 3.0
## [personality, difficulty] of each seat, drawn at random.
const AIS := [["Ave", "Hard"], ["Turtle", "Hard"], ["Attila", "Hard"]]
## A match still undecided after this many days starts over.
const MAX_ROUNDS := 150
## Seconds the end of a match stays on screen before the next.
const RESTART_DELAY := 4.0
## Seconds a unit takes to slide to its new tile.
const SLIDE := 0.25
## Radians per second of the camera's drift.
const DRIFT_SPEED := 0.04

var engine: GameEngine = GameEngine.new()
var viewport: SubViewport
var world: Node2D
var board: Node2D
var camera: Camera2D
var view: Dictionary = {}
var map_size := Vector2.ZERO
## The match being shown: [map id, map file text, map seed, players]; empty for none.
var setup: Array = []
var _clock := 0.0
var _end_clock := 0.0
var _drift := 0.0


func _ready() -> void:
	stretch = true
	set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	mouse_filter = Control.MOUSE_FILTER_IGNORE
	visible = false
	viewport = SubViewport.new()
	viewport.disable_3d = true
	viewport.handle_input_locally = false
	viewport.gui_disable_input = true
	add_child(viewport)
	camera = Camera2D.new()
	viewport.add_child(camera)


## Plays `players` AIs on the map `map_id` (its file `text`; `map_seed` for a generated map,
## whose id is not a file in Maps/). A no-op when the same setup is already playing.
func play(map_id: String, text: String, map_seed: int, players: int, generated: bool) -> void:
	var next := [map_id, text, map_seed, players, generated]
	if next == setup and not view.is_empty():
		return
	setup = next
	_start()


func _start() -> void:
	view = {}
	_end_clock = 0.0
	_clock = 0.0
	var civs: Array = Session.catalog.civs
	var seats := []
	for i in int(setup[3]):
		var ai: Array = AIS.pick_random()
		seats.append({
			"civ": civs.pick_random().id, "is_ai": true, "personality": ai[0],
			"difficulty": ai[1], "ai_cheats": {"income_bonus": 0, "unit_cap_bonus": 0},
			"team": 0, "start_position": null,
		})
	var seed := randi()
	var config := {
		"match_id": seed, "seed": seed, "mode": "Hotseat",
		"map_id": null if setup[4] else setup[0], "map_seed": setup[2] if setup[4] else 0,
		"player_configs": seats, "starting_age": "Dark", "victory_condition": "Conquest",
		"blackmap": false, "fog_of_war": false, "heroes_enabled": false,
		"civ_specials": true, "random_events": true, "bonus_units": false,
		"garrison_bonus": false, "experiments": [],
	}
	var r = JSON.parse_string(engine.new_match(JSON.stringify(config), setup[0], setup[1]))
	if not r is Dictionary or not r.ok:
		push_warning("menu background: %s" % (r.error if r is Dictionary else "no answer"))
		visible = false
		return
	if world != null:
		world.queue_free()
	world = Node2D.new()
	viewport.add_child(world)
	viewport.move_child(world, 0)
	var terrain: Dictionary = JSON.parse_string(engine.get_terrain())
	var terrain_layer := TerrainLayer.new()
	world.add_child(terrain_layer)
	terrain_layer.build(terrain)
	board = Board.new()
	world.add_child(board)
	map_size = Vector2(terrain.width, terrain.height) * T
	view = JSON.parse_string(engine.get_view(0))
	board.update_view(view)
	visible = true
	_frame(0.0)


func _process(delta: float) -> void:
	if view.is_empty():
		return
	_frame(delta)
	if view.outcome != null or int(view.round) > MAX_ROUNDS or not engine.is_ai_turn():
		_end_clock += delta
		if _end_clock >= RESTART_DELAY:
			_start()
		return
	_clock += delta
	if _clock < STEP:
		return
	# A slow frame plays one command, not a burst.
	_clock = fmod(_clock, STEP)
	engine.ai_step()
	var before := {}
	for id in board.unit_nodes:
		before[id] = board.unit_nodes[id].position
	view = JSON.parse_string(engine.get_view(0))
	board.update_view(view)
	# Units slide to their new tile instead of jumping.
	for id in board.unit_nodes:
		var n: Node2D = board.unit_nodes[id]
		if before.has(id) and before[id] != n.position:
			var to := n.position
			n.position = before[id]
			n.create_tween().tween_property(n, "position", to, SLIDE)


## The camera: zoomed so the map covers the screen, drifting back and forth along whatever of
## it does not fit.
func _frame(delta: float) -> void:
	var screen := Vector2(size)
	if map_size.x <= 0 or screen.x <= 0 or screen.y <= 0:
		return
	var z := maxf(screen.x / map_size.x, screen.y / map_size.y)
	camera.zoom = Vector2(z, z)
	_drift += delta * DRIFT_SPEED
	var slack := (map_size - screen / z) / 2.0
	camera.position = map_size / 2.0 + Vector2(slack.x * sin(_drift), slack.y * cos(_drift * 0.7))
