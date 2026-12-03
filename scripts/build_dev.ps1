# Сборка GDExtension и копирование в godot\bin (Windows).
$ErrorActionPreference = "Stop"
Push-Location "$PSScriptRoot\..\rust"
cargo build -p navi_gd --release
New-Item -ItemType Directory -Force "..\godot\bin" | Out-Null
Copy-Item "target\release\navi_gd.dll" "..\godot\bin\" -Force
Pop-Location
