extends Node2D
const CENTER := Vector2(114, 624)
const RADIUS := 67.0
const BUTTONS := [
	[Vector2(835, 632), 66.0, "Удар", 1],
	[Vector2(694, 654), 47.0, "Рывок", 2],
	[Vector2(637, 551), 39.0, "1", 4],
	[Vector2(735, 551), 39.0, "2", 8],
	[Vector2(833, 531), 37.0, "3", 16],
	[Vector2(520, 670), 37.0, "Взять", 32],
	[Vector2(1150, 675), 40.0, "Заново", 128],
]
var finger := -1
var movement := Vector2.ZERO
var active := false

func _ready() -> void:
	active = OS.get_name() == "Android" or "--touch" in OS.get_cmdline_user_args()
	visible = active
	set_process_input(active)
	z_index = 100

func send(mask: int = 0, target: Vector2 = Vector2.ZERO) -> void:
	get_parent().call("mobile_input", movement, target, mask)

func update_stick(pos: Vector2) -> void:
	movement = ((pos - CENTER) / RADIUS).limit_length()
	if movement.length() < 0.14:
		movement = Vector2.ZERO
	send()
	queue_redraw()

func _input(event: InputEvent) -> void:
	if not active:
		return
	if event is InputEventScreenTouch:
		if not event.pressed or event.canceled:
			if event.index == finger:
				finger = -1
				movement = Vector2.ZERO
				send()
				queue_redraw()
			return
		var pos: Vector2 = event.position
		if finger < 0 and pos.distance_to(CENTER) <= RADIUS + 22.0:
			finger = event.index
			update_stick(pos)
		else:
			for button in BUTTONS:
				if pos.distance_to(button[0]) <= float(button[1]):
					send(int(button[3]))
					get_viewport().set_input_as_handled()
					return
			if pos.x < 936.0 and pos.y >= 65.0 and pos.y < 520.0:
				send(65, pos)
		get_viewport().set_input_as_handled()
	elif event is InputEventScreenDrag and event.index == finger:
		update_stick(event.position)
		get_viewport().set_input_as_handled()

func _notification(what: int) -> void:
	if what == NOTIFICATION_APPLICATION_FOCUS_OUT or what == NOTIFICATION_APPLICATION_PAUSED:
		finger = -1
		movement = Vector2.ZERO
		if active and is_instance_valid(get_parent()):
			send()
			queue_redraw()

func _draw() -> void:
	if not active:
		return
	draw_circle(CENTER, RADIUS, Color(0.10, 0.12, 0.12, 0.8))
	draw_arc(CENTER, RADIUS, 0.0, TAU, 48, Color("b8a47a"), 2.0, true)
	draw_circle(CENTER + movement * RADIUS, 26.0, Color(0.63, 0.57, 0.43, 0.9))
	var font := ThemeDB.fallback_font
	for button in BUTTONS:
		var pos: Vector2 = button[0]
		var radius: float = button[1]
		var label: String = button[2]
		draw_circle(pos, radius, Color(0.16, 0.14, 0.12, 0.88))
		draw_arc(pos, radius, 0.0, TAU, 48, Color("ad9465"), 2.0, true)
		var size := font.get_string_size(label, HORIZONTAL_ALIGNMENT_LEFT, -1, 18)
		draw_string(font, pos + Vector2(-size.x * 0.5, 6), label, HORIZONTAL_ALIGNMENT_LEFT, -1, 18, Color("e4d8ba"))
