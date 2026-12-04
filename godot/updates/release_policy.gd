extends RefCounted
## Pure selection rules; no networking or filesystem access.

const REPO := "https://github.com/RebelGun222/chernolesye"
const API := "https://api.github.com/repos/RebelGun222/chernolesye/releases/latest"
const MAX_BYTES := 1024 * 1024 * 1024

static func version(value: String) -> PackedInt32Array:
	var regex := RegEx.new()
	regex.compile("^(0|[1-9][0-9]{0,8})\\.(0|[1-9][0-9]{0,8})\\.(0|[1-9][0-9]{0,8})$")
	var found := regex.search(value)
	if found == null or found.get_string() != value:
		return PackedInt32Array()
	return PackedInt32Array([int(found.get_string(1)), int(found.get_string(2)), int(found.get_string(3))])

static func is_newer(remote: String, local: String) -> bool:
	var a := version(remote)
	var b := version(local)
	if a.size() != 3 or b.size() != 3:
		return false
	for i in range(3):
		if a[i] != b[i]:
			return a[i] > b[i]
	return false

static func select(data: Variant, current: String, platform: String) -> Dictionary:
	if not data is Dictionary:
		return {}
	if data.get("draft", true) != false or data.get("prerelease", true) != false:
		return {}
	var tag := str(data.get("tag_name", ""))
	if not tag.begins_with("v") or not is_newer(tag.substr(1), current):
		return {}
	var name := ""
	match platform:
		"Windows": name = "Chernolesye-windows.zip"
		"macOS": name = "Chernolesye-macOS.zip"
		"Android": name = "Chernolesye-android.apk"
		_: return {}
	var assets: Variant = data.get("assets", [])
	if not assets is Array:
		return {}
	# Only the canonical URL of the selected asset, not a URL supplied by arbitrary metadata.
	var expected := REPO + "/releases/download/" + tag + "/" + name
	var digest_pattern := RegEx.new()
	digest_pattern.compile("^sha256:[a-f0-9]{64}$")
	for asset in assets:
		if not asset is Dictionary or asset.get("name") != name:
			continue
		if asset.get("state") != "uploaded" or asset.get("browser_download_url") != expected:
			return {}
		var digest := str(asset.get("digest", ""))
		var found := digest_pattern.search(digest)
		if found == null or found.get_string() != digest:
			return {}
		var size: Variant = asset.get("size")
		if typeof(size) != TYPE_INT and typeof(size) != TYPE_FLOAT:
			return {}
		if size <= 0 or size > MAX_BYTES or float(size) != floor(float(size)):
			return {}
		return {"tag": tag, "name": name, "url": expected, "size": int(size), "sha256": digest.substr(7)}
	return {}
