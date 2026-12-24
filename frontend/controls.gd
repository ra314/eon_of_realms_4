class_name Controls
## Keyboard and controller bindings, so the game plays without a mouse. `install` adds the
## actions to the InputMap at startup; menus use Godot's own ui_* actions (arrows / d-pad / left
## stick to move between buttons, Enter / Space / A to press, Esc / B to go back).
##
## Button names follow Godot's (Xbox) layout: A = bottom face button (Cross), B = right (Circle),
## X = left (Square), Y = top (Triangle).

## How far a trigger must be pressed to count. Low: some pads' triggers report only a quarter
## to a half of their range when held fully (a PowerA Xbox pad's left trigger peaked near 0.5).
const TRIGGER_DEADZONE := 0.1

## [action, keys, pad buttons, pad axes as [axis, direction], optional deadzone (default 0.5)].
## A key given as [key, true] needs Shift held.
const BINDINGS := [
	["map_up", [KEY_UP], [JOY_BUTTON_DPAD_UP], [[JOY_AXIS_LEFT_Y, -1.0]]],
	["map_down", [KEY_DOWN], [JOY_BUTTON_DPAD_DOWN], [[JOY_AXIS_LEFT_Y, 1.0]]],
	["map_left", [KEY_LEFT], [JOY_BUTTON_DPAD_LEFT], [[JOY_AXIS_LEFT_X, -1.0]]],
	["map_right", [KEY_RIGHT], [JOY_BUTTON_DPAD_RIGHT], [[JOY_AXIS_LEFT_X, 1.0]]],
	["map_select", [KEY_ENTER, KEY_KP_ENTER, KEY_SPACE], [JOY_BUTTON_A], []],
	["pan_up", [KEY_W], [], [[JOY_AXIS_RIGHT_Y, -1.0]]],
	["pan_down", [KEY_S], [], [[JOY_AXIS_RIGHT_Y, 1.0]]],
	["pan_left", [KEY_A], [], [[JOY_AXIS_RIGHT_X, -1.0]]],
	["pan_right", [KEY_D], [], [[JOY_AXIS_RIGHT_X, 1.0]]],
	["zoom_in", [KEY_EQUAL, KEY_KP_ADD], [], [[JOY_AXIS_TRIGGER_RIGHT, 1.0]], TRIGGER_DEADZONE],
	["zoom_out", [KEY_MINUS, KEY_KP_SUBTRACT], [], [[JOY_AXIS_TRIGGER_LEFT, 1.0]], TRIGGER_DEADZONE],
	["next_unit", [KEY_TAB], [JOY_BUTTON_RIGHT_SHOULDER], []],
	["cycle_layer", [KEY_Q], [JOY_BUTTON_LEFT_SHOULDER], []],
	["research_menu", [KEY_R], [JOY_BUTTON_X], []],
	["empire_review", [KEY_E], [JOY_BUTTON_Y], []],
	["end_turn", [KEY_END, [KEY_ENTER, true]], [JOY_BUTTON_START], []],
	["game_menu", [], [JOY_BUTTON_BACK], []],
	["controls_help", [KEY_F1], [], []],
]

## What each control does, for the Controls screen: [what, keyboard, controller].
const HELP := [
	["Move the cursor", "Arrow keys / mouse", "D-pad / left stick"],
	["Select, or act on the cursor tile", "Enter / Space / left click", "A (Cross)"],
	["Open the selection's actions", "Enter on the selection", "A on the selection"],
	["What something does", "Move to it / hover", "Move to it in the panel"],
	["Back / deselect / undo a move", "Esc", "B (Circle)"],
	["Close a menu", "Esc", "B (Circle)"],
	["Cursor to the next unit that hasn't moved", "Tab", "RB (R1)"],
	["Unit → building → terrain on the tile", "Q", "LB (L1)"],
	["Research", "R", "X (Square)"],
	["Empire Review", "E", "Y (Triangle)"],
	["End Turn", "End / Shift+Enter", "Start"],
	["Game menu", "Esc (nothing selected)", "Back / Select"],
	["Pan the map", "W A S D / right or middle drag", "Right stick"],
	["Zoom", "- / = / mouse wheel", "LT / RT (L2 / R2)"],
	["This list of controls", "F1", "Back, then Controls"],
]


## Godot's own menu actions have no controller buttons for accept and cancel: add A and B.
const MENU_BUTTONS := [["ui_accept", JOY_BUTTON_A], ["ui_cancel", JOY_BUTTON_B]]


static func install() -> void:
	for m in MENU_BUTTONS:
		var has := InputMap.action_get_events(m[0]).any(func(e): return e is InputEventJoypadButton and e.button_index == m[1])
		if not has:
			var e := InputEventJoypadButton.new()
			e.device = -1
			e.button_index = m[1]
			InputMap.action_add_event(m[0], e)
	for b in BINDINGS:
		var action: String = b[0]
		if InputMap.has_action(action):
			continue
		InputMap.add_action(action, b[4] if b.size() > 4 else 0.5)
		for k in b[1]:
			var e := InputEventKey.new()
			if k is Array:
				e.keycode = k[0]
				e.shift_pressed = k[1]
			else:
				e.keycode = k
			InputMap.action_add_event(action, e)
		for j in b[2]:
			var e := InputEventJoypadButton.new()
			e.device = -1
			e.button_index = j
			InputMap.action_add_event(action, e)
		for a in b[3]:
			var e := InputEventJoypadMotion.new()
			e.device = -1
			e.axis = a[0]
			e.axis_value = a[1]
			InputMap.action_add_event(action, e)


## A menu key pressed while nothing has focus: focuses the first control of the top-most screen
## under `node` (the last child holding one: an open overlay before the screen beneath it).
static func focus_top(node: Node) -> bool:
	for i in range(node.get_child_count() - 1, -1, -1):
		var c := node.get_child(i)
		if c.is_queued_for_deletion() or ("visible" in c and not c.visible):
			continue
		if c is Control:
			var f := first_focusable(c)
			if f != null:
				f.grab_focus()
				return true
		elif focus_top(c):
			return true
	return false


static func first_focusable(c: Control) -> Control:
	if c.is_queued_for_deletion() or not c.is_visible_in_tree():
		return null
	# Not something that only explains itself (FocusTip.explain): there is nothing to press.
	if c.focus_mode != Control.FOCUS_NONE and not (c is BaseButton and c.disabled) and not c.has_meta("tip"):
		return c
	for child in c.get_children():
		if child is Control:
			var f := first_focusable(child)
			if f != null:
				return f
	return null


## Left / right move along each row of buttons under `c` (wrapping at the ends), rather than to
## whichever control lies nearest that way, e.g. a wide button in the row above.
static func link_rows(c: Node) -> void:
	if c == null or not is_instance_valid(c):
		return
	for child in c.get_children():
		link_rows(child)
	if not c is HBoxContainer:
		return
	var row: Array = buttons(c).filter(func(b): return b.get_parent() == c or b.get_parent().get_parent() == c)
	if row.size() < 2:
		return
	for i in row.size():
		row[i].focus_neighbor_left = row[i].get_path_to(row[i - 1])
		row[i].focus_neighbor_right = row[i].get_path_to(row[(i + 1) % row.size()])


## Every focusable, enabled button under `c`, in order.
static func buttons(c: Node) -> Array:
	var out := []
	for child in c.get_children():
		if child.is_queued_for_deletion():
			continue
		if child is BaseButton and child.focus_mode != Control.FOCUS_NONE and not child.disabled and child.visible:
			out.append(child)
		out.append_array(buttons(child))
	return out
