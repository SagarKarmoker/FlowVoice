# Architecture

## The shape of the system

```
┌──────────────────────────────────────────────────────────────────────────────┐
│ Desktop UI — Tauri 2 + React            apps/flowvoice-desktop               │
│   floating widget · settings · history · dictation modes                     │
└───────────────────────────────┬──────────────────────────────────────────────┘
                                │ IPC: 18 commands + 2 events
┌───────────────────────────────▼──────────────────────────────────────────────┐
│ Rust application core                   apps/flowvoice-desktop/src-tauri     │
│   session management · global shortcut · tray · settings · history           │
└───────┬─────────────────────────┬───────────────────────┬────────────────────┘
        │                         │                       │
┌───────▼─────────┐    ┌──────────▼──────────┐   ┌────────▼─────────┐
│ Audio engine    │    │ ASR engine          │   │ Text processor   │
│ flowvoice-core  │    │ flowvoice-core      │   │ flowvoice-refine │
│ WAV/CPAL/pw     │    │ TinyASR + tinylid   │   │ Exact/Refine/Dict│
└───────┬─────────┘    └──────────┬──────────┘   └────────┬─────────┘
        │                         │                       │
        └─────────────┬───────────┴───────────┬───────────┘
                      ▼                       ▼
            ┌──────────────────┐    ┌────────────────────┐
            │ Text insertion   │    │ History + settings │
            │ flowvoice-platform│    │ JSON in app config │
            └────────┬─────────┘    └────────────────────┘
                     ▼
        VS Code · browser · Gmail · WhatsApp · ChatGPT
```

## Crates

| Path | Responsibility | What it must not do |
| --- | --- | --- |
| `crates/flowvoice-core` | Model store, audio decode/capture, the language decision, streaming sessions, file transcription | Know about windows, settings files or the OS |
| `crates/flowvoice-refine` | Text processor: `Exact`, `Refine`, dictionary replacements | Touch audio, files or the OS |
| `crates/flowvoice-platform` | Clipboard, paste/typing commands, focused window title, capability probe | Know about models or dictation |
| `apps/flowvoice-desktop/src-tauri` | Tauri commands, tray, global shortcut, worker thread, JSON persistence | Contain recognition or text rules |
| `apps/flowvoice-desktop/src` | React UI (two windows: `main`, `widget`) | Shell out to anything |
| `apps/flowvoice-cli` | The same core on a terminal | Duplicate logic from the crates |
| `apps/flowvoice-benchmark` | Measurement harness | Be part of the product |
| `vendor/tinyasr` | Upstream ASR library (Apache-2.0) | Be modified |

## Threads

There are exactly two threads doing real work:

1. **The dictation worker** (`src-tauri/src/dictation.rs`) — owns the `Engine` (the loaded models) and the microphone.
   It starts on first use, loads models lazily, and processes one dictation at a time: read 20 ms → `Dictation::push`
   → emit an event. Interruption is checked at every 20 ms boundary, so stopping is instant. Models are loaded once
   and never shared across threads, which is why the UI thread never blocks.
2. **The UI thread** — Tauri's event loop. It only marshals commands and events; no decoding happens here.

Extra decoding threads (up to 8, `min(cores, 8)`) are created by tinyasr itself (`Models::set_threads`) for matrix
work inside a single step. Results are identical for any thread count.

The model download runs on a third, short-lived thread; it only writes files.

## The language decision

TinyASR recognizes in **exactly one language** per session and takes no list, so the app cannot know the language
before the user speaks. The sequence is:

1. `Dictation::push` buffers audio while no session exists (English and Bengali are different model packs, so the
   session cannot exist yet).
2. After 1 s of buffered audio it asks `tinylid` (`Engine::detect`) which of the loaded languages is spoken. The VAD
   inside tinylid only hears speech, so silence and noise do not trigger a decision.
3. On an answer: open a tinyasr `Session` in that language and replay the buffer into it. From then on audio goes
   straight into the session.
4. If tinylid hears nothing, the attempt is retried only after another half second of audio arrives (otherwise it
   would run a model on every 20 ms frame), and the buffer is capped at 4 s so a silent session does not grow.

A pinned language (`--lang`, the UI switch, `lang` in settings) skips steps 1–3 entirely.

Consequences worth knowing: switching languages mid-sentence starts a new sentence, and a very short utterance in the
"wrong" language may be decided the other way. Both are tinyasr's semantics, not a bug here.

## Text flow after recognition

```
tinyasr events:  commit(words) · partial(open, tail) · eou(p) · replace(words)
        │
        ▼  Transcript (flowvoice-core::text)
committed (final, grows)  +  live (committed + open + tail, repainted)
        │
        ▼  Processor (flowvoice-refine), applied at insert time, not while speaking
Exact: whitespace tidy      Refine: fillers, spoken punctuation, scratch-that, sentence case
        │
        ▼  dictionary replacements (whole word, case-insensitive)
        │
        ▼  platform::insert  → clipboard + paste keystroke  → restore clipboard
```

`live` is for the widget; `committed` is what gets inserted. That split is what makes the UI feel instant without
inserting text the recognizer will still rewrite.

End of turn (`Event::Eou`, p > 0.5) is the "they finished the sentence" signal: the widget shows it, and the app
inserts when the key is released (push-to-talk) or when the toggle is pressed again.

## Context biasing (the dictionary)

Three sources feed the recognizer, in priority order because tinyasr keeps one context graph:

1. **Phrases** (`settings.phrases`) — `set_context_phrases`, the user's explicit dictionary.
2. **Focused window title** (`settings.contextBias`) — `set_context([(title, 2.0)])`, so "Message to Rahim - Slack"
   spells *Rahim*.
3. **Replacements** — not biasing at all: whole-word rewrites applied after recognition, for words the model has no
   token for.

## Persistence

| File | Contents | Written by |
| --- | --- | --- |
| `settings.json` | every preference, camelCase for the UI | `set_settings` command |
| `history.json` | last N dictations with app title, duration, method, raw + final text | worker, capped by `historyLimit` |
| `$XDG_DATA_HOME/flowvoice/models/*` | model files | background download on launch |

Nothing else is written; audio is never stored.

## Notable decisions

- **Vendored TinyASR.** A git dependency clones the upstream repository including ~200+ MiB of model files; the crate
  is not on crates.io. `vendor/tinyasr` is the crate source (Apache-2.0) with the upstream `LICENSE`, updated by
  `scripts/update-tinyasr.sh`-style sparse clone (see [installation.md](installation.md#updating-tinyasr)).
- **Microphone through `pw-record` on Linux by default.** `cpal` needs `libasound2-dev` to build; a subprocess needs
  nothing and works on every PipeWire desktop. macOS and Windows always use CPAL (`--features cpal` on Linux for
  ALSA/CPAL).
- **Effects at the edges.** Everything that touches the OS lives in a small module (`download.rs`, `system.rs`,
  `audio/mic_*.rs`, `commands.rs`, `window.rs`) with the decision logic next to it in tested code. See
  [testing.md](testing.md) for the exact boundary and why it is drawn there.
- **Two windows, one React app.** `main` (settings/history) and `widget` (frameless, always-on-top, transparent)
  share components and styles; the widget is shown by the worker on dictation start and hidden 0.9 s after insert.
- **Flat, border-driven UI.** [DESIGN.md](../DESIGN.md) forbids shadows and gradients; motion is limited to opacity,
  position and border colour, and everything is disabled under `prefers-reduced-motion`.