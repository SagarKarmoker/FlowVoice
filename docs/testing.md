# Testing, coverage and the TDD rule

Every behaviour in FlowVoice is expected to arrive with a test. The gate is `./scripts/coverage.sh`: it runs the whole
suite under `cargo-llvm-cov` and fails unless the measured code is at **100% of lines**, with a short list of
explicitly excluded files (below) that are pure effects on the operating system.

## The loop

```bash
./scripts/test.sh                 # every test, with the models findable
./scripts/test.sh refine          # filter by name
cargo test -p flowvoice-core      # one crate
./scripts/coverage.sh             # the gate
```

`scripts/test.sh` exports `FLOWVOICE_MODELS=<repo>/models`, so the recognition tests find the model files instead of
skipping. Without models they print `skipped: models not installed` and pass, which keeps a fresh clone green.

## What is where

| Test file | Covers | Needs models |
| --- | --- | --- |
| `crates/flowvoice-core/src/audio.rs` (mod tests) | WAV parsing (all formats), resampling, error paths | no |
| `crates/flowvoice-core/src/text.rs` | event → committed/live text, `join` flags, EOU, `Replace` | no |
| `crates/flowvoice-core/src/store.rs` | languages, paths, `needed` dedup, `ensure_via` with a fake downloader, `default_dir_in`, `size_label` | no |
| `crates/flowvoice-core/src/engine.rs` | `Snapshot` JSON, escaping, `join_pieces` | no |
| `crates/flowvoice-core/tests/engine_e2e.rs` | **real** models: load, tinylid detection, streaming dictation, silence, pinning, dictionary, window-title context, file transcription, missing/corrupt models | **yes** |
| `crates/flowvoice-refine/src/lib.rs` | every rule in both languages, replacements, capitalization on/off, line breaks | no |
| `crates/flowvoice-platform/src/lib.rs` | plans per platform with a fake `Effects`, insert/type/paste flows, clipboard restore, capability probe, real-machine smoke | no |
| `apps/flowvoice-cli/tests/cli.rs` | argument parsing, every command, file-as-microphone dictation, JSON, errors | partly |
| `apps/flowvoice-desktop/src-tauri/src/settings.rs` | defaults, round-trip, camelCase JSON, corrupt file | no |
| `apps/flowvoice-desktop/src-tauri/src/history.rs` | push/cap/remove/clear, persistence, corrupt file | no |
| `apps/flowvoice-desktop/src-tauri/src/logic.rs` | model rows, app info, widget placement, hotkey decision, processor, history entry | no |

Audio fixtures: `crates/flowvoice-core/tests/fixtures/*.wav` — LibriSpeech dev-clean clips (public domain), trimmed to
3 s of speech plus a 1.2 s pause so that sentence ends actually happen. The longer clips used for benchmarking live in
`benchmark/audio/` (see [benchmark.md](benchmark.md)).

## The coverage boundary

`cargo-llvm-cov` instruments the compiled code; the gate ignores:

| Excluded | Why | Where the decisions live instead |
| --- | --- | --- |
| `vendor/tinyasr/**` | third-party upstream, vendored | its own repository and tests |
| `crates/flowvoice-core/src/download.rs` | spawns `curl` and `gzip`/`tar` | `Store::ensure_via` is tested with a fake downloader |
| `crates/flowvoice-core/src/audio/mic_pw.rs`, `mic_cpal.rs` | open real audio devices | `Frames`/`FileFrames` (tested) is the seam |
| `crates/flowvoice-platform/src/system.rs` | clipboard, `PATH` lookup, process spawning | every plan and flow in `lib.rs` is tested with `Fake` effects |
| `apps/flowvoice-cli/src/main.rs` | process entry point | the whole CLI is a library (`flowvoice_cli`), tested |
| `apps/flowvoice-benchmark/**` | a measurement harness, run by hand | not part of the product |
| `apps/flowvoice-desktop/src-tauri/src/{lib,window,commands,dictation}.rs` | Tauri builder, tray, window APIs, command wrappers, the worker thread | `logic.rs`, `settings.rs`, `history.rs` hold the decisions and are tested |

The rule behind the list: **decisions are separated from effects.** Anything that can be decided from data is in a
tested module; anything that talks to the OS is a thin, boring function. Adding logic to an excluded file is a
review failure, not a coverage exemption.

What the gate measured at the time of writing:

```
apps/flowvoice-cli/src/lib.rs                    100.00% lines
apps/flowvoice-desktop/src-tauri/src/history.rs   100.00%
apps/flowvoice-desktop/src-tauri/src/logic.rs     100.00%
apps/flowvoice-desktop/src-tauri/src/settings.rs  100.00%
crates/flowvoice-core/src/audio.rs                100.00%
crates/flowvoice-core/src/engine.rs               100.00%
crates/flowvoice-core/src/store.rs                100.00%
crates/flowvoice-core/src/text.rs                 100.00%
crates/flowvoice-platform/src/lib.rs              100.00%
crates/flowvoice-refine/src/lib.rs                100.00%
```

Run `./scripts/coverage.sh` yourself — it prints the same table and fails on any regression.

### The one honest caveat

`llvm-cov` attributes a line of a function's closing brace to the "no error occurred" continuation of a `?` or an
`if let`. For functions whose error path cannot be triggered by any test (a model file that exists but the loader
rejects, a JSON serialisation that cannot fail), that brace shows as an uncovered *line* even though every statement
in the function ran. Where that happened, the code was restructured instead of exempted:

- `Store::needed` — sort + dedup instead of a `contains` branch.
- `History::save` — one parent lookup, one write, no nested `if let`.
- `Engine::load` — the optional `tinypar` and corrupt-`tinylid` cases got their own tests.
- `Dictation::finish` / CLI `dictate` — the "never opened a session" case has a test (silence input).

If a future change reintroduces such a brace, the gate is the place to discover it: it prints the missed line.

## Writing a test

House style, from the existing suites:

- **Name the behaviour**, not the function: `insert_pastes_and_restores_the_clipboard`, `scratch_removes_last_sentence`.
- **Arrange one fake, assert on the data**: `Fake { installed, clipboard, runs, sleeps }` for the platform;
  a `Store` in `std::env::temp_dir()` for anything file-based; `AudioClock`-free fixtures for audio.
- **Assert the reason**, not just failure: `assert!(error.contains("run `flowvoice models`"))`.
- **Both languages where the rule is language-specific** (English and Bengali assertions in one test).
- **Skip loudly** when a dependency is missing: `let Some(store) = models() else { return }` prints the reason and
  passes, so `cargo test` stays green on a fresh clone.
- **No network** in tests: the downloader is injected, the models are a precondition, not a download.
- **No sleeps** except where the platform API needs them (the clipboard restore test asserts the sleep calls instead
  of waiting).

## Regenerating the audio fixtures

```bash
./scripts/make-samples.sh          # Bengali TTS + long English clip into benchmark/audio
cargo run --release -p flowvoice-benchmark -- --lang en "benchmark/audio/en-a.wav:reference text"
```

The unit-test fixtures (`tests/fixtures/*.wav`) are committed; they are 4-second trims with a trailing pause, small
enough to keep the repository honest.