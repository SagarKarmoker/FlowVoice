#!/usr/bin/env bash
# Build the install files and publish them as a GitHub release.
#
#   GH_TOKEN=<token with repo scope> ./scripts/release.sh v0.1.0
#
# Get a token at https://github.com/settings/tokens (classic, "repo" scope) or run `gh auth login` once and use
# `./scripts/release.sh v0.1.0` (the CLI then uses its stored login). The token is read from the environment, never
# written anywhere by this script.
#
# What it uploads: the .deb, the .AppImage, and the portable tar.gz for Linux (the platform this machine can build
# for). macOS dmg and Windows msi must be built on those systems and added to the same release by hand.
set -euo pipefail
cd "$(dirname "$0")/.."
ROOT=$PWD

TAG=${1:-v0.1.0}
BUNDLES="$ROOT/target/release/bundle"
NOTES="$ROOT/docs/release-notes-0.1.0.md"

if ! command -v gh >/dev/null; then
  cat >&2 <<'EOF'
the GitHub CLI (gh) is required.

  # without root, into your home:
  curl -sL https://github.com/cli/cli/releases/download/v2.83.2/gh_2.83.2_linux_amd64.tar.gz |
    tar -xzf - -C /tmp && install -m755 /tmp/gh_2.83.2_linux_amd64/bin/gh ~/.local/bin/gh

then export GH_TOKEN, or run `gh auth login` once.
EOF
  exit 1
fi

if ! gh auth status >/dev/null 2>&1; then
  echo "gh is not authenticated: export GH_TOKEN=<token> or run 'gh auth login'" >&2
  exit 1
fi

echo "== building the install files"
./scripts/package.sh --portable

ASSETS=(
  "$BUNDLES/deb/FlowVoice_0.1.0_amd64.deb"
  "$BUNDLES/appimage/FlowVoice_0.1.0_amd64.AppImage"
  "$ROOT/portable/flowvoice-0.1.0-linux-x86_64.tar.gz"
)
for asset in "${ASSETS[@]}"; do
  [[ -f $asset ]] || { echo "missing $asset (run ./scripts/package.sh)" >&2; exit 1; }
done

echo "== checksums"
CHECKSUMS=$(cd "$ROOT" && sha256sum "${ASSETS[@]}")
printf '%s\n' "$CHECKSUMS"

# The notes ship with the checksums of the files in this very release, so a download can be verified.
NOTES_BUILT=$(mktemp)
cat "$NOTES" > "$NOTES_BUILT"
{
  printf '\n---\n\n## Checksums (sha256)\n\n```\n'
  printf '%s\n' "$CHECKSUMS"
  printf '```\n'
} >> "$NOTES_BUILT"

echo "== creating release $TAG"
if gh release view "$TAG" >/dev/null 2>&1; then
  echo "release $TAG already exists: uploading assets with --clobber"
  gh release upload "$TAG" "${ASSETS[@]}" --clobber
else
  gh release create "$TAG" "${ASSETS[@]}" \
    --title "FlowVoice $TAG" \
    --notes-file "$NOTES_BUILT" \
    --latest
fi

rm -f "$NOTES_BUILT"

echo
gh release view "$TAG" --web 2>/dev/null || gh release view "$TAG"