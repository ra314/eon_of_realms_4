extends Node
## Holding the d-pad or the left stick in a menu keeps moving the focus. Godot repeats a held key
## there by itself, but not a held controller button, which moves the focus only once.

## Seconds before the first repeat, and between repeats (slightly slower than the map cursor's,
## as a list has fewer stops than the map has tiles).
const DELAY := 0.35
const REPEAT := 0.1
const ACTIONS := ["ui_up", "ui_down", "ui_left", "ui_right"]

## The menu action a controller is holding, or "".
var _held := ""
var _wait := 0.0


func _input(event: InputEvent) -> void:
	if not (event is InputEventJoypadButton or event is InputEventJoypadMotion):
		return
	for a in ACTIONS:
		# A held stick keeps sending events: only its first one starts the wait.
		if event.is_action_pressed(a) and (event is InputEventJoypadButton \
				or _held == "" or not Input.is_action_pressed(_held)):
			_held = a
			_wait = DELAY


func _process(delta: float) -> void:
	if _held == "":
		return
	if not Input.is_action_pressed(_held) or not _can_repeat():
		_held = ""
		return
	_wait -= delta
	if _wait <= 0.0:
		_wait = REPEAT
		# To the viewport only, so that Input still tells when the controller lets go.
		var e := InputEventAction.new()
		e.action = _held
		e.pressed = true
		get_viewport().push_input(e)


## Not while the map cursor has the keys (nothing focused; it repeats by itself), nor where Godot
## already repeats a controller's buttons: dropdown lists, trees, item lists and sliders.
func _can_repeat() -> bool:
	var f := get_viewport().gui_get_focus_owner()
	if f == null or not get_window().has_focus() or not get_viewport().get_embedded_subwindows().is_empty():
		return false
	if f is Tree or f is ItemList:
		return false
	return not (f is Slider and _held in ["ui_left", "ui_right"])
