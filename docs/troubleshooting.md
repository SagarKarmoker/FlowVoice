# Troubleshooting

Start with the three facts the app can tell you about itself: the **About** tab (versions, paths, capability table),
the **Preferences** tab (insertion badges), and the CLI (`flowvoice transcribe file.wav`), which exercises the same
core without the UI.

## It does not start

| Symptom | Cause | Fix |
| --- | --- | --- |
| `error while loading shared libraries: libwebkit2gtk-4.1.so.0` | missing WebKitGTK runtime | `sudo apt install libwebkit2gtk-4.1-0` |
| window opens, blank, `Could not connect to localhost` | the dev server is not running (dev build) | `npm run dev` in `apps/flowvoice-desktop`, or use a release build |
| `port 1421 is already in use` | another Vite project | change `server.port` in `vite.config.ts` and `devUrl` in `tauri.conf.json` |
| tray icon missing | no appindicator support | install `libayatana-appindicator3-dev`, or start from the menu entry instead |
| `glib`/`gtk` warnings on startup | theme/portal noise from the desktop | harmless unless the window fails to appear |

## Nothing is happening when I speak

1. **Is the shortcut registered?** Preferences shows the shortcut; if registration failed, an error appears. Change
   it to another combination (`Ctrl+Alt+Space` is a safe pick).
2. **Is audio arriving?** `pw-record --rate 16000 --channels 1 --format f32 /tmp/test.wav` for two seconds, then play it
   back. If that file is silent, FlowVoice is silent too.
3. **Is the microphone blocked?** GNOME Settings → Sound → Input; check the app is not muted in the system mixer.
4. **Is the language right?** A pinned Bengali model will not transcribe English. `Auto` avoids the question.

## Text is recognised but not inserted

This is the platform layer — see [platform-integration.md](platform-integration.md#troubleshooting) for the full
table. The short version:

- Preferences shows `no paste tool` → install `xdotool` (X11) or `ydotool`/`wtype` (Wayland).
- A terminal ignores Ctrl+V → enable *Type characters instead of pasting*.
- macOS → grant Accessibility.
- Text goes to the wrong window → the focused window changed while you dictated.

The dictation is never lost: it is in History, with a **copy** button.

## Wrong or odd words

| Problem | Fix |
| --- | --- |
| Names, brands, jargon misspelled | add them to **Dictionary → Phrases**; raise *Push harder* to 3–5 |
| A word is consistently wrong in a way biasing cannot fix | add a **replacement** (`heard → wanted`) |
| Bengali brand names come out close but not right | both: phrase for the phonetic hint, replacement for the exact spelling |
| Numbers, dates, units misread | say them the way the model expects ("twenty twenty six", "twenty five percent"); the model has no normalisation layer |
| Accent-specific errors | fine-tune a pack on your own audio — see [models.md](models.md#fine-tuning-on-your-own-voice) |
| Paragraphs not respected in long dictations | Refine mode with `tinypar` installed; in Exact mode line breaks are only whitespace |

## The widget does not appear

- *Hide the floating widget when idle* hides it 0.9 s after insert: that is the design, not a fault.
- It is bottom-centre of the **primary** monitor, 96 px above the bottom edge. On a multi-monitor setup with the
  primary display elsewhere, look there.
- If the compositor refuses always-on-top (some tiling Wayland setups), the window still exists — check the tray.

## Models

| Symptom | Cause | Fix |
| --- | --- | --- |
| `cannot load …: run flowvoice models` | model file missing or older/newer than the library | `flowvoice models` (it fills what is missing) |
| download fails repeatedly | no network, proxy, or Hugging Face rate limit | retry; or fetch with `hf download` and put the uncompressed files in the models directory |
| `gunzip failed` | truncated download | delete `*.part.gz` and retry |
| `.tzf` rejected after updating FlowVoice | model/library version mismatch | delete `models/*.tzf` and re-download |
| a store with a corrupt `tinylid.bin` runs but never auto-detects | expected: the identifier is optional | delete and re-download `tinylid.bin` |

## Performance

Measured numbers per clip are in [benchmark.md](benchmark.md). If your machine is slower than the table:

- `threads` = `min(cores, 8)`. On a hybrid CPU, pinning to the performance cores helps; TinyASR accepts your own
  thread pool (`Models::set_parallel_for`).
- The end-of-turn pass is the most expensive step; a longer pause before releasing the key lets it finish.
- Feeding audio faster than realtime (file replay) is throttled by design (re-decodes are budgeted against playback
  time), so a replay of an hour of audio takes minutes, not seconds.
- Laptop on battery: the CPU may be capped; nothing in FlowVoice is GPU-accelerated (all SIMD on the CPU).

## Logs and diagnostics

```bash
RUST_BACKTRACE=1 ./target/release/flowvoice-desktop        # panic backtraces
WEBKIT_DISABLE_DMABUF_RENDERER=1 ./target/release/flowvoice-desktop   # blank window on some GPUs
./target/release/flowvoice transcribe bug.wav --json       # core only
```

There is no telemetry. If you report a bug, include: OS + version, `uname -a`, the About tab's version/platform, the
Preferences capability badges, and the CLI output for the same audio.

## Known limitations (not bugs)

- One language per session; switching mid-sentence starts a new sentence.
- Wayland: global shortcuts depend on the compositor; synthetic paste may need the typing mode.
- No text insertion into password fields (the OS blocks synthetic input there, deliberately).
- History is local JSON, uncapped unless you set the limit; no encryption.
- macOS/Windows builds are written but less exercised than Linux — see [roadmap.md](roadmap.md).