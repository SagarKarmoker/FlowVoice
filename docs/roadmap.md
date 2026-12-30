# Roadmap

What is deliberately not in FlowVoice yet, in the order it would be built. Each item says what "done" looks like, so
it can be judged instead of admired.

## 1. macOS and Windows, proven rather than written

The code paths exist (CPAL capture, `osascript`/PowerShell insertion, focus title, Tauri bundle) but have not been
exercised on those systems here.

**Done when:** a signed `.dmg` and `.msi` exist, a first-run flow handles the macOS Accessibility prompt, the tray and
widget behave under both window managers, and the two test suites (file transcription, live replay) run in CI on both
OSes.

## 2. Wayland-native input

Wayland blocks synthetic grabs and synthetic paste by design.

**Done when:** shortcuts come from the XDG GlobalShortcuts portal, insertion goes through a portal or `uinput` when
the compositor forbids synthetic input, and the app tells the user which path it took.

## 3. The LLM clean-up pass

> "Make it sound like me, not like a transcript."

**Done when:** an optional local model (or a hosted one the user brings a key for) rewrites the Refined text for
disfluencies that rules cannot catch, applies spoken commands that need meaning ("make that a bullet list", "say that
more formally"), and is *off by default* with a diff preview, because a silent rewrite of what a person said is worse
than a stray "um".

Constraints: it must never touch code-mode dictations, must keep the raw text in history, and must run in under
~300 ms or stream so nobody waits.

## 4. First-run onboarding

**Done when:** a new install walks through models (automatic), microphone choice, hotkey, the Accessibility/portal
permission, and a 10-second practice dictation with a live error-rate hint. Today the app is usable immediately but
the permissions and the "why is nothing happening" question are answered only in [troubleshooting.md](troubleshooting.md).

## 5. Packaging and updates

**Done when:** Linux AppImage/deb, macOS dmg (notarized), Windows msi (signed) are produced by a release workflow,
and the app can update itself with a signature check. Tauri's updater makes the last part cheap; signing is the work.

## 6. Per-app profiles

Right now there is one dictionary, one mode and one clipboard behaviour for every app.

**Done when:** a profile per focused application (or per window-title pattern) can override mode, dictionary,
auto-insert, and paste behaviour — e.g. *Exact + typing* in a terminal, *Refine + paste* in a browser. The
`flowvoice_platform::focused_app` title is already there to match on.

## 7. Better long-form dictation

`tinypar` adds paragraphs, but a 10-minute dictation still arrives as one blob in most apps.

**Done when:** Refine can apply list formatting ("bullet one … bullet two"), heading commands, and per-sentence
punctuation models, with a preview in the widget before insertion.

## 8. Quality of life

- Word-level editing commands in the widget ("change the last word to …") backed by `tinyasr` word timings.
- Audio retention for a short window so a mis-inserted sentence can be re-decoded differently.
- Import/export of the dictionary (CSV/JSON), and a dictionary shared between machines.
- Local transcripts of long recordings (meeting notes) — `flowvoice transcribe` already does the work, it needs a UI.

## Not planned

- **Cloud recognition.** The point is that the audio never leaves the machine.
- **A subscription.** Models are Apache-2.0; the app is Apache-2.0.
- **Speaker diarization, emotion, summarisation inside the ASR.** Different models, different product.