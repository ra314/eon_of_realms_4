extends Node2D
## Blackmap (never seen) and Fog of War (seen before, not in sight) for the viewer's team.

const T := Art.TILE
const BLACKMAP := Color("1d1206")
const FOG := Color(0, 0, 0, 0.42)

var width := 0
var visibility := ""
var blanked := false


func update_visibility(w: int, vis: String) -> void:
	width = w
	visibility = vis
	queue_redraw()


## Hides the whole map, between hotseat turns.
func set_hidden(h: bool) -> void:
	blanked = h
	queue_redraw()


func _draw() -> void:
	if width == 0:
		return
	var height := visibility.length() / width
	if blanked:
		draw_rect(Rect2(-T * 50, -T * 50, (width + 100) * T, (height + 100) * T), BLACKMAP)
		return
	for i in visibility.length():
		var v := visibility[i]
		if v == "V":
			continue
		var r := Rect2((i % width) * T, (i / width) * T, T, T)
		draw_rect(r, BLACKMAP if v == "B" else FOG)
