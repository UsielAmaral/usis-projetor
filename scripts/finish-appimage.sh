#!/usr/bin/env bash
# repack tauri's AppImage without libs that must come from the host. usage: finish-appimage.sh OUTPUT
# - libpipewire: bundled copy looks for its plugins in debian paths, so casting fails on other distros
# - libwayland: bundled copy clashes with newer host mesa (blank window)
set -euo pipefail

OUT="$(realpath -m "${1:?output file}")"
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
APPDIR="$ROOT/frontend/src-tauri/target/release/bundle/appimage/USIS Projetor.AppDir"
PLUGIN="${XDG_CACHE_HOME:-$HOME/.cache}/tauri/linuxdeploy-plugin-appimage.AppImage"

[[ -d "$APPDIR" ]] || { echo "missing $APPDIR: run tauri build --bundles appimage first" >&2; exit 1; }
rm -f "$APPDIR"/usr/lib/libpipewire-0.3.so* "$APPDIR"/usr/lib/libwayland-*.so*

chmod -R a+rX "$APPDIR"
chmod +x "$PLUGIN"
rm -f "$OUT"
ARCH=x86_64 APPIMAGE_EXTRACT_AND_RUN=1 LDAI_OUTPUT="$OUT" OUTPUT="$OUT" "$PLUGIN" --appdir "$APPDIR"
[[ -s "$OUT" ]] || { echo "AppImage was not created" >&2; exit 1; }
chmod +x "$OUT"
