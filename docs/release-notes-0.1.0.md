# FlowVoice v0.1.0

On-device dictation for **English and Bengali**, in the shape of Wispr Flow: hold the shortcut, speak, and the words
appear in whichever app has focus. No account, no audio upload, no telemetry — recognition runs on your CPU with
TinyASR (INT4 Zipformer, ~32–35 MiB per language pack).

## What to download

| File | Size | Use it when |
| --- | --- | --- |
| `FlowVoice_0.1.0_amd64.deb` | 3.6 MiB | Debian/Ubuntu/Mint/Pop!_OS — installs the app, menu entry and icon |
| `FlowVoice_0.1.0_amd64.AppImage` | 80.4 MiB | any x86-64 Linux, no install, no root |
| `flowvoice-0.1.0-linux-x86_64.tar.gz` | 4.5 MiB | portable: the app **and** the CLI, plus the `.desktop` launcher |

Models are **not** in these files: English + Bengali (~76 MiB) download automatically on first launch, with progress
in the widget. Nothing else needs the network afterwards.

### Debian / Ubuntu

```bash
sudo apt install ./FlowVoice_0.1.0_amd64.deb
flowvoice-desktop        # or start "FlowVoice" from the menu
```

Runtime dependencies the package pulls in: `xdotool` (text insertion), `libwebkit2gtk-4.1-0`, `libgtk-3-0`,
`libayatana-appindicator3-1`.

### AppImage

```bash
chmod +x FlowVoice_0.1.0_amd64.AppImage
./FlowVoice_0.1.0_amd64.AppImage
# without FUSE:
./FlowVoice_0.1.0_amd64.AppImage --appimage-extract-and-run
```

Also needs `xdotool` on the host (`sudo apt install xdotool`; on Wayland `ydotool` or `wtype`), or the typing mode in
Preferences.

### Portable tarball

```bash
tar -xzf flowvoice-0.1.0-linux-x86_64.tar.gz
cd flowvoice-0.1.0-linux-x86_64
./flowvoice-desktop          # the app
./flowvoice --help           # the CLI
```

## First run

1. English + Bengali models download in the background (76 MiB). The widget and the **Models** tab show progress.
2. Hold **Alt+Space**, speak, release. The text is pasted into the focused app; your previous clipboard is restored.
3. If nothing appears, Preferences shows what the machine can do: clipboard, paste tool, typing tool, window title.
   Terminals need *Type characters instead of pasting*.

## What is in 0.1.0

- **Two languages, decided per dictation** — tinylid listens for the first second, then the session opens in English
  or Bengali. Pinning either skips the guess.
- **Exact and Refine** — raw words for terminals and code; fillers, spoken punctuation ("comma", "new paragraph",
  "scratch that", "দাঁড়ি", "নতুন লাইন"), sentence case and the dictionary for prose.
- **Dictionary** — phrases bias the decoder before it decodes (`ফ্লোভয়েস`, `FlowVoice`, names), replacements rewrite
  whole words after recognition; the focused window's title is the fallback context.
- **Floating widget** — final words in ink, the open guess in grey, waveform while live, end-of-turn confidence.
- **History and preferences** as plain JSON in the app config directory, capped and clearable.
- **English + Bengali models fetch themselves** on first launch.
- **CLI** `flowvoice models / transcribe / dictate` sharing the same core.

Measured on a Ryzen 5 5600G (release build, 8 threads): **36–76× realtime** for file transcription, **2–6× streaming**,
English WER 5.9–10% on LibriSpeech clips, Bengali word-perfect on the longer clip, end-of-turn insertion 0.12 s
(English) / 0.3–0.5 s (Bengali). Numbers and clips: `docs/benchmark.md` in the repository.

## Requirements

- Linux x86-64, PipeWire (`pw-record`) for capture by default, PipeWire/PulseAudio running.
- `xdotool` (X11) or `ydotool`/`wtype` (Wayland) for insertion, unless using the typing mode.
- ~270 MiB of disk for the models once downloaded; ~120 MiB of RAM while dictating.

## Release package status

- The universal macOS `.dmg` and Windows `.msi` / NSIS installer are built by GitHub Actions. These packages are
  unsigned; the macOS app is not notarized.

## Not in this release

- Wayland-native global shortcuts (compositor portals), the optional LLM clean-up pass, code signing, auto-update.

## Verify

```bash
sha256sum FlowVoice_0.1.0_amd64.deb FlowVoice_0.1.0_amd64.AppImage flowvoice-0.1.0-linux-x86_64.tar.gz
```

The platform workflows upload SHA-256 checksum files alongside their installers. After downloading an installer and
its checksum file into the same directory, verify it with:

```bash
sha256sum -c SHA256SUMS-linux.txt   # Ubuntu
sha256sum -c SHA256SUMS-windows.txt # Windows (with sha256sum installed)
shasum -a 256 -c "your-dmg-filename.dmg.sha256" # macOS (use the downloaded DMG's filename)
```

Licences: FlowVoice Apache-2.0; TinyASR library and models Apache-2.0; training data mostly YODAS v3 (CC BY 3.0);
Silero VAD MIT. Full documentation: `docs/` in the repository.