#!/usr/bin/env bash
# FlowVoice coverage gate.
#
# Rule: 100% of the statements in the measured code, or the build fails. The measured code is everything except the
# pure-effect files listed in IGNORE (see docs/testing.md for why each one is excluded). A line may only be listed in
# scripts/coverage-allow.txt with a reason: those are closing braces that llvm-cov attributes to an error path no test
# can reach (`?` in a function whose failure cannot be provoked), never statements.
set -euo pipefail
cd "$(dirname "$0")/.."

export FLOWVOICE_MODELS="${FLOWVOICE_MODELS:-$PWD/models}"
ALLOW_FILE=scripts/coverage-allow.txt

IGNORE='(vendor/|\.cargo/registry|flowvoice-core/src/download\.rs|flowvoice-core/src/audio/mic_|flowvoice-platform/src/system\.rs|flowvoice-cli/src/main\.rs|apps/flowvoice-benchmark/|src-tauri/src/(main|lib|window|commands|dictation)\.rs)'

cargo llvm-cov clean --workspace
mkdir -p target
cargo llvm-cov \
  --workspace \
  --exclude tinyasr \
  --ignore-filename-regex "$IGNORE" \
  --json > target/coverage.json

python3 - "$ALLOW_FILE" target/coverage.json <<'PY'
import collections
import json
import sys

allow_file, json_path = sys.argv[1], sys.argv[2]
report = json.load(open(json_path))
root = report["data"][0]["files"]

allowed = set()
try:
    for line in open(allow_file):
        line = line.strip()
        if not line or line.startswith("#"):
            continue
        path, number = line.split(":")
        allowed.add((path, int(number)))
except FileNotFoundError:
    pass

missed = []
measured = 0
for entry in root:
    name = entry["filename"]
    short = name.split("/FlowVoice/")[-1]
    text = open(name).read().splitlines()
    hits = collections.defaultdict(int)
    for segment in entry["segments"]:
        line, count, has_count = segment[0], segment[2], segment[3]
        if has_count:
            hits[line] += count
    measured += len(hits)
    for line in sorted(hits):
        if hits[line] == 0:
            missed.append((short, line, text[line - 1].strip() if line - 1 < len(text) else ""))

unexpected = [m for m in missed if (m[0], m[1]) not in allowed]
stale = [a for a in allowed if not any(m[0] == a[0] and m[1] == a[1] for m in missed)]

covered = measured - len(missed)
print(f"measured lines: {measured}, missed: {len(missed)} ({len(missed) - len(unexpected)} allowed), "
      f"covered: {covered}/{measured} = {covered / measured * 100:.2f}%")

if stale:
    print("\nallowlist entries that are now covered (delete them):")
    for path, line in sorted(stale):
        print(f"  {path}:{line}")
if unexpected:
    print("\nuncovered lines outside the allowlist:")
    for path, line, source in unexpected:
        print(f"  {path}:{line}  {source[:70]}")
    sys.exit(1)
if stale:
    sys.exit(1)
print("gate passed")
PY