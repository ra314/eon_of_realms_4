extends Control
## A line per player of one score category over the days (REQUIREMENTS.md §13.4), from the
## view's `score_history`. A day with more than one update shows its last.

const CATEGORIES := ["total", "military", "economy", "research", "exploration"]
const PAD_LEFT := 52.0
const PAD_RIGHT := 12.0
const PAD_TOP := 10.0
const PAD_BOTTOM := 28.0
const GRID := Color(1, 1, 1, 0.12)
const AXIS := Color(1, 1, 1, 0.45)

var players: Array = []
var category := "total"
## Per player id: day → that day's last score.
var _days: Dictionary = {}
var _last_day := 1
var _top := 100


func _init() -> void:
	custom_minimum_size = Vector2(560, 260)
	mouse_filter = Control.MOUSE_FILTER_IGNORE


func set_players(list: Array) -> void:
	players = list
	_days.clear()
	_last_day = 1
	for p in players:
		var days := {}
		for r in p.get("score_history", []):
			days[int(r.round)] = r.score
			_last_day = maxi(_last_day, int(r.round))
		_days[int(p.id)] = days
	_rescale()


func set_category(c: String) -> void:
	category = c
	_rescale()


func _rescale() -> void:
	var most := 0
	for days in _days.values():
		for s in days.values():
			most = maxi(most, int(s[category]))
	_top = _nice_ceiling(most)
	queue_redraw()


## The smallest 1, 2 or 5 × 10^n at or above `v` (at least 100), so the grid lines read evenly.
static func _nice_ceiling(v: int) -> int:
	var step := 100
	while step * 5 < v:
		step *= 10
	for m: int in [1, 2, 5]:
		if step * m >= v:
			return step * m
	return step * 5


func _draw() -> void:
	var font := ThemeDB.fallback_font
	var fs := 13
	var plot := Rect2(PAD_LEFT, PAD_TOP, size.x - PAD_LEFT - PAD_RIGHT, size.y - PAD_TOP - PAD_BOTTOM)
	# Horizontal grid with value labels.
	for i: int in 5:
		var v := _top * i / 4
		var y := plot.end.y - plot.size.y * i / 4.0
		draw_line(Vector2(plot.position.x, y), Vector2(plot.end.x, y), GRID if i > 0 else AXIS)
		draw_string(font, Vector2(0, y + fs * 0.35), str(v), HORIZONTAL_ALIGNMENT_RIGHT, PAD_LEFT - 6, fs, Ui.TEXT_DIM)
	draw_line(plot.position, Vector2(plot.position.x, plot.end.y), AXIS)
	# Day labels along the bottom, at most about eight.
	var span := maxi(1, _last_day - 1)
	var every := maxi(1, ceili(_last_day / 8.0))
	for d: int in range(1, _last_day + 1):
		if (d - 1) % every != 0 and d != _last_day:
			continue
		var x := _x(plot, d, span)
		draw_string(font, Vector2(x - 20, plot.end.y + fs + 6), str(d), HORIZONTAL_ALIGNMENT_CENTER, 40, fs, Ui.TEXT_DIM)
	draw_string(font, Vector2(0, plot.end.y + fs + 6), "Day", HORIZONTAL_ALIGNMENT_RIGHT, PAD_LEFT - 6, fs, Ui.TEXT_DIM)
	# One line per player.
	for p in players:
		var days: Dictionary = _days.get(int(p.id), {})
		if days.is_empty():
			continue
		var color := Art.player_color(int(p.id)).lightened(0.2)
		if p.get("defeated", false):
			color.a = 0.5
		var keys := days.keys()
		keys.sort()
		var pts := PackedVector2Array()
		for d in keys:
			pts.append(Vector2(_x(plot, d, span), plot.end.y - plot.size.y * int(days[d][category]) / float(_top)))
		if pts.size() > 1:
			draw_polyline(pts, color, 2.5, true)
		for pt in pts:
			draw_circle(pt, 3.0 if pts.size() < 40 else 1.5, color)


func _x(plot: Rect2, day: int, span: int) -> float:
	if _last_day == 1:
		return plot.position.x + plot.size.x / 2
	return plot.position.x + plot.size.x * (day - 1) / float(span)
