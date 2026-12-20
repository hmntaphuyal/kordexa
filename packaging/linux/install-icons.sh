#!/usr/bin/env bash
set -euo pipefail

# Installs Kordexa's hicolor theme icons and .desktop launcher entry into
# either /usr/share (system-wide, with root) or ~/.local/share (per-user).

PREFIX="${1:-${XDG_DATA_HOME:-$HOME/.local/share}}"
REPO_ROOT="$(cd "$(dirname "$0")/../.." && pwd)"

install -Dm644 "$REPO_ROOT/src-tauri/icons/32x32.png" \
  "$PREFIX/icons/hicolor/32x32/apps/kordexa.png"
install -Dm644 "$REPO_ROOT/src-tauri/icons/64x64.png" \
  "$PREFIX/icons/hicolor/64x64/apps/kordexa.png"
install -Dm644 "$REPO_ROOT/src-tauri/icons/128x128.png" \
  "$PREFIX/icons/hicolor/128x128/apps/kordexa.png"
install -Dm644 "$REPO_ROOT/src-tauri/icons/128x128@2x.png" \
  "$PREFIX/icons/hicolor/256x256/apps/kordexa.png"
install -Dm644 "$REPO_ROOT/src-tauri/icons/icon.png" \
  "$PREFIX/icons/hicolor/512x512/apps/kordexa.png"
install -Dm644 "$REPO_ROOT/public/assets/branding/kordexa-icon.svg" \
  "$PREFIX/icons/hicolor/scalable/apps/kordexa.svg"
install -Dm644 "$REPO_ROOT/packaging/linux/org.kordexa.desktop" \
  "$PREFIX/applications/org.kordexa.desktop"

if command -v gtk-update-icon-cache >/dev/null 2>&1; then
  gtk-update-icon-cache -f -t "$PREFIX/icons/hicolor" || true
fi
if command -v update-desktop-database >/dev/null 2>&1; then
  update-desktop-database "$PREFIX/applications" || true
fi

echo "Installed Kordexa icons and desktop entry to $PREFIX"
