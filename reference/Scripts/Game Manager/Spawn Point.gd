class_name SpawnPoint
extends TextureRect

var player_name := ENUMS.PLAYER_NAME.UNSET

func set_spawn_name(nickname: String) -> void:
	%Label.text = nickname

func set_spawn_size(new_size: float) -> void:
	%Sizer.scale = Vector2.ONE * new_size
