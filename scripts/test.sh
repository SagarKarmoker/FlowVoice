#!/usr/bin/env bash
# FlowVoice test loop: every test, with the model files findable.
#
#   ./scripts/test.sh              all tests
#   ./scripts/test.sh refine       tests whose name contains "refine"
#
# The recognition tests (engine_e2e, cli) need `models/`; without it they print "skipped" and pass.
set -euo pipefail
cd "$(dirname "$0")/.."

export FLOWVOICE_MODELS="${FLOWVOICE_MODELS:-$PWD/models}"
if [[ ! -d $FLOWVOICE_MODELS ]]; then
  echo "note: $FLOWVOICE_MODELS not found — recognition tests will skip (run 'cargo run --release -p flowvoice-cli -- models')" >&2
fi

cargo test --workspace "$@"