extends SceneTree

const Policy = preload("res://updates/release_policy.gd")
var failures := 0

func check(condition: bool, message: String) -> void:
	if not condition:
		failures += 1
		printerr(message)

func _initialize() -> void:
	check(Policy.is_newer("0.10.0", "0.9.9"), "numeric comparison")
	check(not Policy.is_newer("1.0.0", "1.0.0"), "equal version")
	check(not Policy.is_newer("0.9.0", "1.0.0"), "downgrade")
	for malformed in ["1.0", "01.0.0", "1.0.0-rc", "1.0.0\n", "1.0.0/../x"]:
		check(Policy.version(malformed).is_empty(), "invalid: " + malformed)
	var tag := "v0.2.0"
	var name := "Chernolesye-windows.zip"
	var asset := {"name": name, "state": "uploaded", "browser_download_url": Policy.REPO + "/releases/download/" + tag + "/" + name, "size": 100, "digest": "sha256:" + "a".repeat(64)}
	var release := {"tag_name": tag, "draft": false, "prerelease": false, "assets": [asset]}
	check(Policy.select(release, "0.1.0", "Windows").get("size") == 100, "Windows asset")
	check(Policy.select(release, "0.2.0", "Windows").is_empty(), "same version")
	check(Policy.select(release, "0.1.0", "macOS").is_empty(), "wrong platform")
	var mac := asset.duplicate()
	mac.name = "Chernolesye-macOS.zip"
	mac.browser_download_url = Policy.REPO + "/releases/download/" + tag + "/" + mac.name
	release.assets.append(mac)
	check(Policy.select(release, "0.1.0", "macOS").get("name") == mac.name, "Mac asset")
	for bad in [{"browser_download_url": "https://example.com/a.zip"}, {"digest": ""}, {"size": -1}, {"size": 1.5}, {"size": 9999999999}, {"state": "new"}]:
		var copy := release.duplicate(true)
		copy.assets[0].merge(bad, true)
		check(Policy.select(copy, "0.1.0", "Windows").is_empty(), "invalid asset: " + str(bad))
	var apk := asset.duplicate()
	apk.name = "Chernolesye-android.apk"
	apk.browser_download_url = Policy.REPO + "/releases/download/" + tag + "/" + apk.name
	check(Policy.select(release, "0.1.0", "Android").is_empty(), "missing APK")
	release.assets.append(apk)
	check(Policy.select(release, "0.1.0", "Android").get("name") == apk.name, "Android asset")
	release.prerelease = true
	check(Policy.select(release, "0.1.0", "Windows").is_empty(), "pre-release")
	check(Policy.select(null, "0.1.0", "Windows").is_empty(), "invalid JSON")
	print("Update policy failures: ", failures)
	quit(0 if failures == 0 else 1)
