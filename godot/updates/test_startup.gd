extends SceneTree

# Test actual controls and download verification without calling external services.
class Harness extends "res://updates/startup.gd":
	var continued := false
	func _ready() -> void:
		_create_ui()
	func _start_game() -> void:
		continued = true

func _initialize() -> void:
	call_deferred("_run")

func _run() -> void:
	var node := Harness.new()
	root.add_child(node)
	var failures := 0
	var payload := "test archive".to_utf8_buffer()
	var path := "user://updater-test-fixture.bin"
	var f := FileAccess.open(path, FileAccess.WRITE)
	if f == null:
		quit(1)
		return
	f.store_buffer(payload)
	f.close()
	var asset := {"name": "Chernolesye-windows.zip", "state": "uploaded", "browser_download_url": "https://github.com/RebelGun222/chernolesye/releases/download/v0.2.1/Chernolesye-windows.zip", "size": payload.size(), "digest": "sha256:" + FileAccess.get_sha256(path)}
	var data := {"tag_name": "v0.2.1", "draft": false, "prerelease": false, "assets": [asset]}
	if node._offer(data, "0.2.1", "Windows"):
		failures += 1
	if not node._offer(data, "0.2.0", "Windows"):
		failures += 1
	if node._action.disabled or node._action.text != "Обновить" or node._later.text != "Позже":
		failures += 1
	if not node._matches(path):
		failures += 1
	node._release["sha256"] = "0".repeat(64)
	if node._matches(path):
		failures += 1
	node._later.pressed.emit()
	if not node.continued:
		failures += 1
	DirAccess.remove_absolute(path)
	node.queue_free()
	print("Startup UI failures: ", failures)
	quit(0 if failures == 0 else 1)
