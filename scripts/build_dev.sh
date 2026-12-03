#!/usr/bin/env bash
# Сборка GDExtension и копирование в godot/bin (Linux/macOS).
set -euo pipefail
cd "$(dirname "$0")/../rust"
cargo build -p navi_gd "$@"
PROFILE=debug; [[ " $* " == *" --release "* ]] && PROFILE=release
mkdir -p ../godot/bin
cp -v target/$PROFILE/libnavi_gd.* ../godot/bin/ 2>/dev/null || true
