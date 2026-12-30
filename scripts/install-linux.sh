#!/usr/bin/env bash
# Put a FlowVoice launcher in the applications menu and on the desktop: the "button" to start it.
#
#   ./scripts/install-linux.sh             build (release) and install for the current user
#   ./scripts/install-linux.sh --no-build  install what was already built
#   ./scripts/install-linux.sh --uninstall remove the launcher again
#
# This is the no-packaging route. For .deb / AppImage / dmg / msi install files use ./scripts/package.sh.
#
# Installs into ~/.local/share/applications/flowvoice.desktop plus the binary path, and copies a clickable icon to
# the Desktop when one is detected (GNOME, KDE, XFCE). Remove with ./scripts/install-linux.sh --uninstall.
set -euo pipefail
cd "$(dirname "$0")/.."
ROOT=$PWD
APP_ID=flowvoice
BIN="$ROOT/target/release/flowvoice-desktop"
ICON_SRC="$ROOT/apps/flowvoice-desktop/src-tauri/icons/icon.png"
APPS="${XDG_DATA_HOME:-$HOME/.local/share}/applications"
ICONS="${XDG_DATA_HOME:-$HOME/.local/share}/icons/hicolor/512x512/apps"

uninstall() {
  rm -f "$APPS/$APP_ID.desktop" "$ICONS/$APP_ID.png"
  for desktop in "$HOME/Desktop" "$HOME/桌面" "$HOME/Desktop/Applications"; do
    rm -f "$desktop/$APP_ID.desktop"
  done
  echo "removed the FlowVoice launcher"
  exit 0
}
if [[ ${1:-} == "--uninstall" ]]; then uninstall; fi

if [[ ${1:-} != "--no-build" ]]; then
  echo "building (release)…"
  npm --prefix apps/flowvoice-desktop ci --no-fund --no-audit >/dev/null 2>&1 || npm --prefix apps/flowvoice-desktop install --no-fund --no-audit
  npm --prefix apps/flowvoice-desktop run build >/dev/null
  cargo build --release -p flowvoice-desktop
fi
[[ -x $BIN ]] || { echo "missing $BIN: run without --no-build" >&2; exit 1; }

mkdir -p "$APPS" "$ICONS"
cp "$ICON_SRC" "$ICONS/$APP_ID.png"

write_desktop() {
  cat > "$1" <<EOF
[Desktop Entry]
Type=Application
Name=FlowVoice
GenericName=Voice dictation
Comment=On-device dictation for English and Bengali (Alt+Space)
Exec=$BIN
Icon=$ICONS/$APP_ID.png
Terminal=false
Categories=Utility;Office;Accessibility;
Keywords=dictation;speech;voice;transcription;bangla;bengali;
StartupWMClass=flowvoice-desktop
SingleMainWindow=true
Actions=Dictate;

[Desktop Action Dictate]
Name=Start dictating
Exec=$BIN
EOF
  chmod +x "$1"
}

write_desktop "$APPS/$APP_ID.desktop"
printf 'installed the menu entry: %s\n' "$APPS/$APP_ID.desktop"

# A copy on the desktop is what people mean by "a shortcut button".
DESKTOP_DIR=$(xdg-user-dir DESKTOP 2>/dev/null || echo "$HOME/Desktop")
if [[ -d $DESKTOP_DIR ]]; then
  write_desktop "$DESKTOP_DIR/$APP_ID.desktop"
  # GNOME wants the launcher marked trusted before it runs on double-click.
  if command -v gio >/dev/null; then
    gio set "$DESKTOP_DIR/$APP_ID.desktop" metadata::trusted true 2>/dev/null || true
  fi
  chmod +x "$DESKTOP_DIR/$APP_ID.desktop" 2>/dev/null || true
  printf 'installed the desktop shortcut: %s\n' "$DESKTOP_DIR/$APP_ID.desktop"
else
  echo "no Desktop directory found: only the menu entry was installed"
fi

echo
echo "Start it from the menu, the desktop icon, or by running: $BIN"
echo "Then hold Alt+Space (or your own shortcut) and speak."