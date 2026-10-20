extends VBoxContainer
class_name Notifications

# GENERAL PURPOSE NOTIFICATION SYSTEM
####### 
var notifications: Array = []

func create_label(text: String, _size: int = Main.DEFAULT_FONT_SIZE) -> Label:
	var new_notification = Label.new()
	new_notification.text = text
	#notification.add_theme_font_override("font", font)
	new_notification.add_theme_font_size_override("font_size", _size)
	return new_notification

@rpc("any_peer", "call_local")
func create_notification_real(notification_str, duration=3):
	var new_notification = create_label(notification_str)
	%Notifications.add_child(new_notification)
	notifications.append(new_notification)
	var err = get_tree().create_timer(duration).timeout.connect(delete_last_notification)
	if err: printerr("Failed to create connection: " + str(err))

func delete_last_notification():
	if notifications.is_empty():
		return
	
	var curr_notification = notifications.pop_front()
	%Notifications.remove_child(curr_notification)
	curr_notification.queue_free()
#######
