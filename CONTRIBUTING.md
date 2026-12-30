# Contributing

FlowVoice is a small system with clear boundaries. The rules below are what keeps it maintainable; they are enforced
by `./scripts/coverage.sh` and the tests, not by good intentions.

## The loop

```bash
./scripts/test.sh            # everything, with models findable
cargo test -p flowvoice-refine
./scripts/coverage.sh        # the 100% gate
npm --prefix apps/flowvoice-desktop run build   # UI type-checks + builds
```

Write the test first when the change is a rule (text processing, wording of an error, a plan for a platform). Write
it after when the change is wiring (a Tauri command that only forwards). Either way, the commit that adds behaviour
adds the test that pins it.

## Where code goes

| You are changing | File | Test file |
| --- | --- | --- |
| how audio is decoded or captured | `crates/flowvoice-core/src/audio.rs` (+ `audio/mic_*`) | the `mod tests` in that file |
| the language decision or a session | `crates/flowvoice-core/src/engine.rs` | `crates/flowvoice-core/tests/engine_e2e.rs` |
| which files a language needs | `crates/flowvoice-core/src/store.rs` | its `mod tests` |
| how events become text | `crates/flowvoice-core/src/text.rs` | its `mod tests` |
| a text-processing rule | `crates/flowvoice-refine/src/lib.rs` | its `mod tests` |
| a new OS integration | `crates/flowvoice-platform/src/lib.rs` (decisions) + `system.rs` (effects) | the `Fake` tests |
| a preference | `apps/flowvoice-desktop/src-tauri/src/settings.rs` | its `mod tests` |
| a decision in the app (placement, hotkey, rows) | `.../src-tauri/src/logic.rs` | its `mod tests` |
| the worker thread, tray, window APIs | `.../src-tauri/src/{dictation,lib,window,commands}.rs` | not directly tested — keep them thin |
| a screen, a component, motion | `apps/flowvoice-desktop/src/**` | `tsc` + the app |
| a CLI command | `apps/flowvoice-cli/src/lib.rs` | `apps/flowvoice-cli/tests/cli.rs` |

## Hard rules

1. **Decisions out of effect files.** If you can decide something from data, it belongs in `logic.rs`,
   `flowvoice-refine`, `flowvoice-core` or `flowvoice-platform::lib` — not in a Tauri command, a worker thread or a
   process spawner. `scripts/coverage.sh` excludes the effect files; logic hidden there is logic nobody tests.
2. **No new dependency without a note.** The three crates are dependency-free on purpose (`flowvoice-core`: TinyASR
   only; `flowvoice-refine`: none; `flowvoice-platform`: `arboard` + `serde`). Add something only with a paragraph in
   the PR explaining what it replaces.
3. **Do not modify `vendor/tinyasr`.** Patch upstream or update the vendored copy wholesale (see
   [installation.md](docs/installation.md#updating-tinyasr)).
4. **Two languages, always.** Every rule and every test that can be language-specific gets an English and a Bengali
   case. Bengali has no letter case; its sentence end is `।`.
5. **No network, no sleeps in tests.** Inject the downloader (`Store::ensure_via`), the clock (`Engine::set_clock`), the
   audio source (`Frames`) and the OS (`Effects`). Assert effects instead of waiting for them.
6. **Skip loudly.** A test that needs models prints why it skipped and passes; it never fails a fresh clone.
7. **UI: DESIGN.md is the contract.** Cream canvas, ink chambers, lavender for the only action colour, 2px borders,
   32px cards / 40–80px chambers, 12px buttons, pill badges, no shadows, no gradients. Motion is opacity, position
   and border colour only, and disabled under `prefers-reduced-motion`.
8. **Errors are sentences.** `"missing bn.tzf for বাংলা: run `flowvoice models` to download it"`, not `"io error"`.

## Commits

```
<area>: <what changed, imperative>

Why it changed, what was measured or observed, and the test that pins it.
```

`area` is one of `core`, `refine`, `platform`, `app`, `cli`, `docs`, `bench`, `vendor`.

## Before pushing

```bash
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
./scripts/test.sh
./scripts/coverage.sh
npm --prefix apps/flowvoice-desktop run build
```

All five must pass. Coverage below 100% of the measured code is a failure, unless the line is a documented closing
brace in `scripts/coverage-allow.txt`.