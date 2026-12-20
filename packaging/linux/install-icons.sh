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
# For a user-local install, also place the built release binary on the user's
# PATH and point the launcher at its absolute path so the application grid/dock
# entry works immediately in the current desktop session.
DESKTOP_SOURCE="$REPO_ROOT/packaging/linux/org.kordexa.desktop"
if [[ "$PREFIX" == "$HOME/.local/share" || "$PREFIX" == "$HOME/.local/share/" ]] \
  && [[ "${KORDEXA_INSTALL_BINARY:-1}" == "1" ]] \
  && [[ -x "$REPO_ROOT/src-tauri/target/release/kordexa" ]]; then
  install -Dm755 "$REPO_ROOT/src-tauri/target/release/kordexa" "$HOME/.local/bin/kordexa"
  DESKTOP_SOURCE="$(mktemp)"
  trap 'rm -f "$DESKTOP_SOURCE"' EXIT
  sed "s|^Exec=kordexa|Exec=$HOME/.local/bin/kordexa|" \
    "$REPO_ROOT/packaging/linux/org.kordexa.desktop" > "$DESKTOP_SOURCE"
fi

install -Dm644 "$DESKTOP_SOURCE" "$PREFIX/applications/org.kordexa.desktop"

if command -v gtk-update-icon-cache >/dev/null 2>&1; then
  gtk-update-icon-cache -f -t "$PREFIX/icons/hicolor" || true
fi
if command -v update-desktop-database >/dev/null 2>&1; then
  update-desktop-database "$PREFIX/applications" || true
fi

echo "Installed Kordexa icons and desktop entry to $PREFIX"
