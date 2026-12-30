# FlowVoice documentation

On-device dictation for **English and Bengali**, in the shape of [Wispr Flow](https://wisprflow.ai/): press the
shortcut, speak, and the words land in whatever app has focus. Recognition is [TinyASR](https://huggingface.co/TelegramMessenger/TinyASR)
— INT4 Zipformer packs with punctuation, capitalization, timings, Silero VAD and an end-of-turn head.

| Document | Read it when |
| --- | --- |
| [architecture.md](architecture.md) | You want to know how the pieces fit: UI → core → audio/ASR/text/insertion, and why. |
| [installation.md](installation.md) | You are installing, building or packaging FlowVoice on Linux, macOS or Windows — including where the `.deb` / AppImage / dmg / msi end up. |
| [landing-page.md](landing-page.md) | You are changing or redeploying the product page — the Worker, the custom domain and the redirect rule that has to let it through. |
| [usage.md](usage.md) | You are using the app: widget, shortcut, modes, dictionary, history. |
| [models.md](models.md) | You need to know what is downloaded, where it lives, and what the licences allow. |
| [text-processing.md](text-processing.md) | You are changing what happens between the recognizer and the app (Exact/Refine/Dictionary). |
| [platform-integration.md](platform-integration.md) | Text is not appearing in your app, or you are adding a new OS/way to insert. |
| [cli.md](cli.md) | You want the terminal: `flowvoice models / transcribe / dictate`. |
| [testing.md](testing.md) | You are changing code: TDD loop, fixtures, the coverage gate, what is excluded and why. |
| [benchmark.md](benchmark.md) | You want numbers: realtime factor, WPM, WER for both languages on real audio. |
| [troubleshooting.md](troubleshooting.md) | Something is broken. |
| [roadmap.md](roadmap.md) | You want to know what is deliberately not done yet. |

Root documents: [README.md](../README.md) (what and why), [DESIGN.md](../DESIGN.md) (visual system),
[CONTRIBUTING.md](../CONTRIBUTING.md) (rules for changes).

## The 60-second version

```
hold Alt+Space  →  audio (16 kHz)  →  TinyASR session  →  partial words in the widget
                                   ↘  tinylid picks en/bn from the first second you speak
release         →  end-of-turn pass  →  Refine or Exact  →  dictionary  →  paste into the focused app  →  history
```

Everything after the microphone stays on the machine: models, decoding, text processing, insertion. The only network
access is the one-time model download from Hugging Face.