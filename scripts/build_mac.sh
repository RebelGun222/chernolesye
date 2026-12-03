#!/usr/bin/env bash
# Универсальная (Intel + Apple Silicon) библиотека для macOS → godot/bin
set -euo pipefail
cd "$(dirname "$0")/../rust"
rustup target add x86_64-apple-darwin aarch64-apple-darwin
cargo build -p navi_gd --release --target x86_64-apple-darwin
cargo build -p navi_gd --release --target aarch64-apple-darwin
mkdir -p ../godot/bin
lipo -create \
  target/x86_64-apple-darwin/release/libnavi_gd.dylib \
  target/aarch64-apple-darwin/release/libnavi_gd.dylib \
  -output ../godot/bin/libnavi_gd.dylib
lipo -info ../godot/bin/libnavi_gd.dylib
