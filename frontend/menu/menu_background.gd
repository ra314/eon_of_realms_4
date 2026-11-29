extends SubViewportContainer
## Behind the main menu: a live match of scripted AIs with what the menu has selected (map,
## players, civilizations, teams, starts, age, victory and options), at three commands a
## second, with the camera drifting slowly over the map. Every seat is a Hard AI with a random
## personality (Ave, Turtle or Attila), without cheats; Blackmap and Fog of War are always off,
## so the whole match shows. A new match starts when one ends (or runs past MAX_ROUNDS) and
## whenever the menu's selection changes.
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
## What the menu had selected for the match shown: its config without the seeds, and the map.
var setup := ""
var _config: Dictionary = {}
var _map_id := ""
var _map_text := ""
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


## Plays the menu's `config` (a MatchConfig, as for Session.start_match) on the map `map_id`,
## whose file is `text`. A no-op while the same selection is already playing.
func play(config: Dictionary, map_id: String, text: String) -> void:
	var key := config.duplicate(true)
	key.erase("match_id")
	key.erase("seed")
	var next := JSON.stringify([key, map_id])
	if next == setup and not view.is_empty():
		return
	setup = next
	_config = config
	_map_id = map_id
	_map_text = text
	_start()


func _start() -> void:
	view = {}
	_end_clock = 0.0
	_clock = 0.0
	var config := _config.duplicate(true)
	var seed := randi()
	config.match_id = seed
	config.seed = seed
	config.blackmap = false
	config.fog_of_war = false
	for p in config.player_configs:
		var ai: Array = AIS.pick_random()
		p.is_ai = true
		p.personality = ai[0]
		p.difficulty = ai[1]
		p.ai_cheats = {"income_bonus": 0, "unit_cap_bonus": 0}
	var r = JSON.parse_string(engine.new_match(JSON.stringify(config), _map_id, _map_text))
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
