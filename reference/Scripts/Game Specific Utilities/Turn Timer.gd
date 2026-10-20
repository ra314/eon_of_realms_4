class_name TurnTimer
extends Control

const TIMEOUT_GRACE_PERIOD = 5
var tracked_player : Player

# Init nodes.
func _ready():
	%PrimaryTimer.one_shot = true
	%GraceTimer.one_shot = true

# Start the timer for a given player.
func start():
	var time := _available_time(tracked_player)
	pause(false)
	%PrimaryTimer.start(time)
	Utils.disconnect_all(%PrimaryTimer)
	Utils.disconnect_all(%GraceTimer)
	%PrimaryTimer.timeout.connect(warning_timeout)
	# Revert from potentially turning red on timeout.
	%Time.add_theme_color_override("font_color", Color.DIM_GRAY)
	show_timer(true)

func pause(toggle: bool):
	%PrimaryTimer.paused = toggle
	%GraceTimer.paused = toggle

func show_timer(toggle: bool):
	self.visible = toggle

# Visualize the countdown.
func _process(_delta : float) -> void:
	var time = %PrimaryTimer.time_left
	%Time.text = Utils.format_seconds(time, true) #use_milliseconds

# Turn red on timeout.
func warning_timeout():
	%Time.add_theme_color_override("font_color", Color.RED)
	%GraceTimer.start(TIMEOUT_GRACE_PERIOD)
	%GraceTimer.timeout.connect(true_timeout)

func true_timeout():
	var str_p_name := Utils.enum_to_str(ENUMS.PLAYER_NAME, tracked_player.player_name)
	tracked_player.gm.logger.log_info("Enforcing timeout on " + str_p_name)
	tracked_player.gm.end_day(true) #is_confirmed

# Returns the amount of time available for a player to compelte their turn. 
# (in seconds)
# For the first 5 days this is a fixed amount.
# For subsequent days, the amount is based on 
# the number of actions that you have available as a player.
const TIME_PER_ACTION = 3
const BASE_TIME_PER_DAY = 10
func _available_time(player: Player) -> int:
	if player.day_count == 1:
		return 10
	if player.day_count <= 5:
		return 30
	return (TIME_PER_ACTION * _available_actions(player)) + BASE_TIME_PER_DAY

# Returns the number of actions a player has available to them.
# This is scaled based on the number of units and buildings the player has.
func _available_actions(player: Player) -> int:
	var num_units := len(player.get_all_units())
	var num_buildings := 0
	# No extra time is provided for buildings that cannot train units.
	for building: Building in player.get_all_buildings():
		var b_name := building.P.combatant_enum
		if b_name in ConstData.BUILDING_NAME_TO_AGE_TO_UNITS or \
			b_name == ENUMS.COMBATANT_NAME.MARKET:
			num_buildings += 1
	return num_buildings+num_units
