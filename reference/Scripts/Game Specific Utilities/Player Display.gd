class_name PlayerDisplay
extends Button

var _gm : GameManager = null

func setup(lobby_player: LobbyPlayer, is_me: bool = false) -> void:
	%Player_Name.text = lobby_player.get_nickname()
	
	if is_me:
		%Player_Name.text += "\n(You)"
	pause_time(true)
	
	if not _gm.are_turn_timers_enabled:
		get_timer().show_timer(false)

func set_player(player: Player):
	%Timer.tracked_player = player

func start_time() -> void:
	if not _gm.are_turn_timers_enabled:
		return
	
	%Timer.start()

func get_timer() -> TurnTimer:
	return %Timer

func pause_time(toggle: bool) -> void:
	if not _gm.are_turn_timers_enabled:
		return
	
	%Timer.pause(toggle)

func show_timer(toggle: bool) -> void:
	if not _gm.are_turn_timers_enabled:
		return
	
	%Timer.show_timer(toggle)
