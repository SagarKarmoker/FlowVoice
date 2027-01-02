#!/usr/bin/env bash
# Publish a GitHub release; platform workflows build and upload its install files.
#
#   GH_TOKEN=<token with repo scope> ./scripts/release.sh v0.1.0
#
# Get a token at https://github.com/settings/tokens (classic, "repo" scope) or run `gh auth login` once and use
# `./scripts/release.sh v0.1.0` (the CLI then uses its stored login). The token is read from the environment, never
# written anywhere by this script.
#
# Publishing the release triggers the Ubuntu, macOS, and Windows workflows. Each adds its install files and checksum.
set -euo pipefail
cd "$(dirname "$0")/.."

TAG=${1:-v0.1.0}
NOTES="docs/release-notes-0.1.0.md"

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

echo "== publishing release $TAG"
if gh release view "$TAG" >/dev/null 2>&1; then
  echo "release $TAG already exists; use the platform workflows to rebuild its assets"
else
  gh release create "$TAG" \
    --title "FlowVoice $TAG" \
    --notes-file "$NOTES" \
    --latest
fi

echo
gh release view "$TAG" --web 2>/dev/null || gh release view "$TAG"