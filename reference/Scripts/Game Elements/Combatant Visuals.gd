class_name CombatantVisuals
extends Control

const COLOR_DICT : Dictionary = {
	ENUMS.TEAM_COLOR.RED: preload("res://Shaders/Team_Color_Red.tres"),
	ENUMS.TEAM_COLOR.BLUE: preload("res://Shaders/Team_Color_Blue.tres"),
	ENUMS.TEAM_COLOR.GREEN: preload("res://Shaders/Team_Color_Green.tres"),
	ENUMS.TEAM_COLOR.YELLOW: preload("res://Shaders/Team_Color_Yellow.tres"),
	ENUMS.TEAM_COLOR.CYAN: preload("res://Shaders/Team_Color_Cyan.tres"),
	ENUMS.TEAM_COLOR.PURPLE: preload("res://Shaders/Team_Color_Purple.tres"),
	ENUMS.TEAM_COLOR.FUCHSIA: preload("res://Shaders/Team_Color_Fuchsia.tres"),
	ENUMS.TEAM_COLOR.ORANGE: preload("res://Shaders/Team_Color_Orange.tres"),
}

func init(is_on_map: bool, is_clickable: bool, is_being_built: bool, P: Combatant) -> void:
	# Set the sprite of the unit
	%Sprite.texture = CombatantAssetLoader.get_asset(P.player.civ_enum, P.combatant_enum, P.is_building(), is_being_built, false)
	
	if ExperimentFlags.ANIMATED_UNITS:
		var asset : Variant = CombatantAssetLoader.get_asset(P.player.civ_enum, P.combatant_enum, P.is_building(), is_being_built, true)
		if asset is SpriteFrames:
			var frames : SpriteFrames = asset as SpriteFrames
			
			if frames:
				%Animated_Sprite.sprite_frames = frames
				%Animated_Sprite.autoplay = "Idle"
				%Animated_Sprite.visible = true
				%Sprite.visible = false
			
			%Animated_Sprite.position = Vector2(-64,-128)
	
	var color_shader : ShaderMaterial = COLOR_DICT.get(P.player.color, null) as ShaderMaterial
	if color_shader:
		color_shader = color_shader.duplicate()
		%Sprite.material = color_shader
		%Animated_Sprite.material = color_shader
	
	var my_team := P.gm._root.me.team_name as ENUMS.TEAM_NAME
	# In online games, players on opposite teams will face left
	if P.gm._root.is_online_game and my_team != P.player.team_enum:
		%Sprite.flip_h = true
		%Animated_Sprite.flip_h = true
	# +1 because of UNSET team_name
	# ODD Teamed Players face left in offline games
	elif (P.player.team_enum + 1) % 2 == 1:
		%Sprite.flip_h = true
		%Animated_Sprite.flip_h = true
	
	assert(%Sprite.texture != null)
	if %Sprite.texture.get_size() != Vector2(256,256):
		%Sprite.scale = Vector2(0.25,0.25)
	else:
		%Sprite.position = Vector2(-64,-128)
	
	# TODO initialize Button.

# Health is assumed to be between 0 to 100.
# Health is not stored here. Combatant.gd handles that data.
func set_health(health: int) -> void:
	%Health.value = health
	%Health.visible = (health != 100)

const ANIMATION_UNIT_FRAMERATE : float = 24.0
const ANIMATION_UNIT_SECOND_ATTACK_DELAY : float = 0.35
func play_animation(animation: ENUMS.ANIMATION, delay: float) -> void:
	var animation_str := Utils.enum_to_str(ENUMS.ANIMATION, animation)
	if not %Animated_Sprite.visible: return 
	if not %Animated_Sprite.sprite_frames.has_animation(animation_str): return
	
	if delay > 0:
		await get_tree().create_timer(delay).timeout
	
	%Animated_Sprite.play(animation_str)
	var animation_duration : float = \
		%Animated_Sprite.sprite_frames.get_frame_count(animation_str) as float \
		/ ANIMATION_UNIT_FRAMERATE
	
	# I use a timer instead of a signal to avoid hangups
	# if the sprite frames are messed with due to latency or other issues
	await get_tree().create_timer(animation_duration).timeout

	%Animated_Sprite.play("Idle")
	shuffle_animation()

func set_gray(toggle: bool) -> void:
	%Sprite.material.set_shader_parameter("gray_percentage", 1.0 if toggle else 0.0)
	if not %Animated_Sprite.visible: return 
	%Animated_Sprite.material.set_shader_parameter("gray_percentage", 1.0 if toggle else 0.0)
	if toggle:
		%Animated_Sprite.stop()
	else:
		%Animated_Sprite.play()
		shuffle_animation()

# Pick a random frame in the animation as the starting frame.
# This prevents units with the same animation pattern from syncing together
# which can be visually robotic looking.
func shuffle_animation() -> void:
	var sprite_frames : SpriteFrames = %Animated_Sprite.sprite_frames
	%Animated_Sprite.frame = randi_range(0, sprite_frames.get_frame_count(%Animated_Sprite.animation))
