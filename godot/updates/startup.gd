extends Node
## Startup presentation. The game scene is instantiated only when the player continues.

const Policy = preload("res://updates/release_policy.gd")
const GAME = preload("res://main.tscn")
const DIR := "user://updates"
const HEADERS := ["Accept: application/vnd.github+json", "User-Agent: Chernolesye-Updater"]

var _layer: CanvasLayer
var _request: HTTPRequest
var _status: Label
var _action: Button
var _later: Button
var _progress: ProgressBar
var _release: Dictionary = {}
var _part := ""
var _final := ""
var _state := "checking"
var _started := false

func _ready() -> void:
	if DisplayServer.get_name() == "headless" or "--demo" in OS.get_cmdline_user_args() or "--no-update" in OS.get_cmdline_user_args():
		_start_game()
		return
	if OS.get_name() not in ["Windows", "macOS", "Android"]:
		_start_game()
		return
	_create_ui()
	_request = HTTPRequest.new()
	add_child(_request)
	_request.use_threads = true
	_request.timeout = 10.0
	_request.body_size_limit = 1024 * 1024
	_request.request_completed.connect(_completed)
	if _request.request(Policy.API, PackedStringArray(HEADERS)) != OK:
		_start_game()

func _create_ui() -> void:
	_layer = CanvasLayer.new()
	add_child(_layer)
	var bg := ColorRect.new()
	bg.color = Color("151b1c")
	_layer.add_child(bg)
	bg.set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	var center := CenterContainer.new()
	bg.add_child(center)
	center.set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	var panel := PanelContainer.new()
	center.add_child(panel)
	panel.custom_minimum_size = Vector2(510, 0)
	var style := StyleBoxFlat.new()
	style.bg_color = Color("262b29")
	style.border_color = Color("8b7752")
	style.set_border_width_all(1)
	style.set_corner_radius_all(8)
	style.content_margin_left = 28
	style.content_margin_right = 28
	style.content_margin_top = 24
	style.content_margin_bottom = 24
	panel.add_theme_stylebox_override("panel", style)
	var col := VBoxContainer.new()
	col.add_theme_constant_override("separation", 14)
	panel.add_child(col)
	var title := Label.new()
	title.text = "ЧЕРНОЛЕСЬЕ"
	title.add_theme_font_size_override("font_size", 28)
	title.add_theme_color_override("font_color", Color("d4bd86"))
	col.add_child(title)
	_status = Label.new()
	_status.text = "Проверяем обновления…"
	_status.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	_status.custom_minimum_size.x = 450
	col.add_child(_status)
	_progress = ProgressBar.new()
	_progress.hide()
	col.add_child(_progress)
	var buttons := HBoxContainer.new()
	col.add_child(buttons)
	_action = Button.new()
	_action.text = "Обновить"
	_action.disabled = true
	_action.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	_action.pressed.connect(_on_action)
	buttons.add_child(_action)
	_later = Button.new()
	_later.text = "Позже"
	_later.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	_later.pressed.connect(_start_game)
	buttons.add_child(_later)
	_later.grab_focus()

func _completed(result: int, code: int, _headers: PackedStringArray, body: PackedByteArray) -> void:
	if _started:
		return
	if _state == "checking":
		if result != HTTPRequest.RESULT_SUCCESS or code != 200:
			_start_game()
			return
		if not _offer(JSON.parse_string(body.get_string_from_utf8()), str(ProjectSettings.get_setting("application/config/version", "0.2.0")), OS.get_name()):
			_start_game()
	elif _state == "downloading":
		if result != HTTPRequest.RESULT_SUCCESS or code != 200 or not _matches(_part):
			_fail("Не удалось скачать или проверить архив. Повторите попытку или выберите «Позже».")
			return
		# Do not replace an existing package; keep the prior installation untouched.
		if FileAccess.file_exists(_final) or DirAccess.rename_absolute(_part, _final) != OK:
			_fail("Не удалось сохранить обновление. Проверьте папку обновлений.")
			return
		_ready_package()

func _offer(data: Variant, current: String, platform: String) -> bool:
	_release = Policy.select(data, current, platform)
	if _release.is_empty():
		return false
	_state = "offer"
	_status.text = "Доступна версия %s → %s (%d МБ).\nСкачать новую сборку?" % [current, _release.tag, ceili(float(_release.size) / 1048576.0)]
	_action.disabled = false
	return true

func _matches(path: String) -> bool:
	var file := FileAccess.open(path, FileAccess.READ)
	if file == null:
		return false
	var size := file.get_length()
	file.close()
	return size == int(_release.size) and FileAccess.get_sha256(path) == str(_release.sha256)

func _on_action() -> void:
	if _state == "ready":
		if OS.shell_open(ProjectSettings.globalize_path(_final.get_base_dir())) != OK:
			_status.text = "Архив сохранён: " + ProjectSettings.globalize_path(_final)
		return
	if _state != "offer" and _state != "failed":
		return
	if OS.get_name() == "Android":
		if OS.shell_open(str(_release.url)) == OK:
			_status.text = "APK открыт в браузере. После скачивания установите его через системный установщик."
			_later.text = "Играть"
		else:
			_status.text = "Не удалось открыть загрузку APK."
		return
	var folder := DIR.path_join(str(_release.tag))
	if DirAccess.make_dir_recursive_absolute(folder) != OK:
		_fail("Не удалось создать папку обновлений.")
		return
	_final = folder.path_join(str(_release.name))
	_part = _final + ".part"
	if FileAccess.file_exists(_final):
		if _matches(_final):
			_ready_package()
		else:
			_fail("В папке обновлений уже есть архив с другим содержимым. Удалите его вручную или продолжите игру.")
		return
	_remove_partial()
	_request.download_file = _part
	_request.accept_gzip = false
	_request.timeout = 300.0
	_request.body_size_limit = int(_release.size)
	_state = "downloading"
	_action.disabled = true
	_progress.value = 0
	_progress.show()
	_status.text = "Загрузка обновления…"
	if _request.request(str(_release.url), PackedStringArray(["User-Agent: Chernolesye-Updater", "Accept-Encoding: identity"])) != OK:
		_fail("Не удалось начать загрузку.")

func _process(_delta: float) -> void:
	if _state == "downloading" and not _started:
		_progress.value = 100.0 * float(_request.get_downloaded_bytes()) / float(_release.size)

func _ready_package() -> void:
	_state = "ready"
	_progress.value = 100
	_progress.show()
	_status.text = "Архив скачан и проверен. Откройте папку, распакуйте новую версию отдельно и запустите её. Текущая установка не изменена."
	_action.text = "Открыть папку"
	_action.disabled = false
	_later.text = "Играть"

func _fail(message: String) -> void:
	_remove_partial()
	_state = "failed"
	_status.text = message
	_progress.hide()
	_action.text = "Повторить"
	_action.disabled = false

func _remove_partial() -> void:
	if not _part.is_empty() and FileAccess.file_exists(_part):
		DirAccess.remove_absolute(_part)

func _start_game() -> void:
	if _started:
		return
	_started = true
	if is_instance_valid(_request):
		_request.cancel_request()
	_remove_partial()
	if is_instance_valid(_layer):
		_layer.hide()
		_layer.queue_free()
	set_process(false)
	add_child(GAME.instantiate())
	print("Chernolesye: startup continued to game")
