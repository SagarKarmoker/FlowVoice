#!/usr/bin/env bash
# Build the installable files and, on Linux, a portable tarball.
#
#   ./scripts/package.sh              # deb + AppImage (Linux), or dmg (macOS) / msi+exe (Windows)
#   ./scripts/package.sh --portable   # also a tar.gz with both binaries, the icon and the .desktop file
#
# Artifacts are printed at the end. Nothing here uploads anything.
set -euo pipefail
cd "$(dirname "$0")/.."
ROOT=$PWD
VERSION=$(python3 -c "import json; print(json.load(open('apps/flowvoice-desktop/src-tauri/tauri.conf.json'))['version'])")
APP=apps/flowvoice-desktop
BUNDLES="$ROOT/target/release/bundle"
PORTABLE=0
if [[ ${1:-} == "--portable" ]]; then PORTABLE=1; fi

echo "== building the UI and the bundles (version $VERSION)"
npm --prefix "$APP" ci --no-fund --no-audit >/dev/null 2>&1 || npm --prefix "$APP" install --no-fund --no-audit
npm --prefix "$APP" run build >/dev/null
cargo build --release -p flowvoice-desktop -p flowvoice-cli

case "$(uname -s)" in
  Linux) BUNDLE_ARGS=(--bundles deb,appimage) ;;
  Darwin) BUNDLE_ARGS=(--bundles app,dmg) ;;
  *) BUNDLE_ARGS=(--bundles msi,nsis) ;;
esac

npm --prefix "$APP" run tauri build -- "${BUNDLE_ARGS[@]}" 2>&1 | tail -4

echo
echo "== install files"
find "$BUNDLES" -maxdepth 2 \( -name '*.deb' -o -name '*.AppImage' -o -name '*.dmg' -o -name '*.msi' -o -name '*-setup.exe' -o -name '*.rpm' \) \
  -printf '%10s  %p\n' 2>/dev/null \
  || find "$BUNDLES" -maxdepth 2 \( -name '*.deb' -o -name '*.AppImage' -o -name '*.dmg' -o -name '*.msi' -o -name '*-setup.exe' \) -exec ls -la {} \;

if [[ $PORTABLE == 1 ]]; then
  OUT="$ROOT/portable"
  NAME="flowvoice-$VERSION-$(uname -s | tr '[:upper:]' '[:lower:]')-$(uname -m)"
  STAGE="$OUT/$NAME"
  rm -rf "$STAGE" && mkdir -p "$STAGE"
  cp "$ROOT/target/release/flowvoice-desktop" "$ROOT/target/release/flowvoice" "$STAGE/"
  cp "$APP/src-tauri/icons/icon.png" "$STAGE/flowvoice.png"
  sed -e "s#@BIN@#$STAGE/flowvoice-desktop#" -e "s#@ICON@#$STAGE/flowvoice.png#" \
      "$ROOT/scripts/flowvoice.desktop.in" > "$STAGE/flowvoice.desktop"
  chmod +x "$STAGE/flowvoice.desktop" "$STAGE/flowvoice-desktop" "$STAGE/flowvoice"
  cat > "$STAGE/README.txt" <<EOF
FlowVoice $VERSION — on-device dictation for English and Bengali

Run ./flowvoice-desktop (the app) or ./flowvoice --help (the CLI).
The models (~76 MiB) download on first launch; nothing else needs the network.

Install the launcher:  cp flowvoice.desktop ~/.local/share/applications/
                       cp flowvoice.png ~/.local/share/icons/hicolor/512x512/apps/
Speak with Alt+Space (hold to talk) or the widget's Talk button.
EOF
  tar -C "$OUT" -czf "$OUT/$NAME.tar.gz" "$NAME"
  rm -rf "$STAGE"
  echo
  echo "portable: $OUT/$NAME.tar.gz"
fi