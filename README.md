# FlowVoice

On-device voice dictation for **English and Bengali** — the local, open-source take on the idea
[Wispr Flow](https://wisprflow.ai/) made familiar: press the shortcut, speak, and the words appear in whatever app you
were typing in. No account, no audio upload, no per-word billing.

FlowVoice is an independent project, **inspired by that interaction and not a clone of it**: no Wispr Flow code,
assets, branding or account is used or shared, and there is no affiliation. The interface follows
[DESIGN.md](DESIGN.md); everything — app, CLI, benchmarks, this landing page — lives in this repository.

Recognition is [TinyASR](https://huggingface.co/TelegramMessenger/TinyASR): INT4 Zipformer packs (~32–35 MiB each)
with punctuation, capitalization, word timings, Silero VAD and an end-of-turn head built in.

Measured on a Ryzen 5 5600G: **36–76× realtime** for file transcription, **2–6× realtime** while streaming, English
WER 5.9–10% on LibriSpeech clips, end-of-turn insertion in **0.12 s** (English) / **0.3–0.5 s** (Bengali). Details:
[docs/benchmark.md](docs/benchmark.md).

## What it looks like

![The FlowVoice Dictation view: a dark ink chamber where the words appear, the Exact and Refine processor switch, and both language packs reported ready in the rail](docs/screenshots/dictation.png)

*Idle, with both language packs ready: the ink chamber is where the words land, Exact/Refine sits below it, and the rail
reports what the machine can do — here on Linux x86-64 with PipeWire capture. Screenshot from this machine, unedited.*

## Landing page

[`index.html`](index.html) at the root is the product page: one file, HTML plus Tailwind, no build step. It is deployed
as an assets-only Worker and served at **<https://flowvoice.sagarkarmoker.me>**; how that is done, and how to redeploy
it, is in [docs/landing-page.md](docs/landing-page.md).

## Documentation

Full set in [`docs/`](docs/README.md):

| | |
| --- | --- |
| [architecture](docs/architecture.md) | how the pieces fit, threads, the language decision, why vendored TinyASR |
| [installation](docs/installation.md) | prerequisites per OS, build, dev, package, launcher |
| [usage](docs/usage.md) | widget, shortcut, modes, dictionary, history |
| [models](docs/models.md) | what is downloaded (English + Bengali, automatic), where, licences, fine-tuning |
| [text-processing](docs/text-processing.md) | Exact / Refine / Dictionary, the spoken-command tables |
| [platform-integration](docs/platform-integration.md) | how text reaches the app, permissions, per-OS matrix |
| [cli](docs/cli.md) | `flowvoice models / transcribe / dictate`, the JSON protocol |
| [testing](docs/testing.md) | TDD loop, fixtures, the coverage gate and its boundary |
| [benchmark](docs/benchmark.md) | realtime factor, WPM, WER/CER for both languages |
| [troubleshooting](docs/troubleshooting.md) | when it does nothing |
| [roadmap](docs/roadmap.md) | what is deliberately not done yet |
| [DESIGN.md](DESIGN.md) | the visual system (cream canvas, ink chambers, lavender actions) |
| [CONTRIBUTING.md](CONTRIBUTING.md) | rules for changes: decisions out of effect files, tests first |

## Install

Installable files either come from the [releases page](https://github.com/SagarKarmoker/FlowVoice/releases) or are
built locally — one command produces every artifact:

```bash
./scripts/package.sh --portable      # build locally
./scripts/release.sh v0.1.0          # build and publish (needs an authenticated gh: GH_TOKEN or `gh auth login`)
```

### Where the files are

| File | Path (after `scripts/package.sh`) | Size | Use it when |
| --- | --- | --- | --- |
| Debian package | `target/release/bundle/deb/FlowVoice_0.1.0_amd64.deb` | 3.6 MiB | Debian/Ubuntu/Mint/Pop!_OS: `apt` handles the menu entry, icon and dependencies |
| AppImage | `target/release/bundle/appimage/FlowVoice_0.1.0_amd64.AppImage` | 80.4 MiB | any x86-64 Linux, no install, no root — copy it anywhere and run |
| Portable tarball | `portable/flowvoice-0.1.0-linux-x86_64.tar.gz` | 4.5 MiB | both binaries (app + CLI), icon and `.desktop` file, no packaging at all |
| macOS app / disk image | `target/release/bundle/macos/FlowVoice.app`, `…/dmg/FlowVoice_0.1.0_<arch>.dmg` | ~5–10 MiB | built **on macOS** (`./scripts/package.sh` picks the bundles per OS) |
| Windows installer | `target/release/bundle/msi/FlowVoice_0.1.0_x64_en-US.msi`, `…/nsis/FlowVoice_0.1.0_x64-setup.exe` | ~5–10 MiB | built **on Windows** |

Models (~76 MiB) are **not** inside these files: the app downloads English + Bengali on first launch, so the packages
stay small and the weights can be updated independently. See [docs/models.md](docs/models.md).

### Linux

**Debian / Ubuntu (recommended)** — installs `/usr/bin/flowvoice-desktop`, `/usr/lib/FlowVoice/`, the icon and the
menu entry, and pulls the runtime dependencies (`xdotool`, `libwebkit2gtk-4.1-0`, `libgtk-3-0`,
`libayatana-appindicator3-1`):

```bash
sudo apt install ./target/release/bundle/deb/FlowVoice_0.1.0_amd64.deb
flowvoice-desktop            # or start "FlowVoice" from the menu
sudo apt remove flow-voice   # uninstall (keeps your settings, history and models)
```

**AppImage** — no install, no root:

```bash
chmod +x FlowVoice_0.1.0_amd64.AppImage
./FlowVoice_0.1.0_amd64.AppImage
# on a system without FUSE:
./FlowVoice_0.1.0_amd64.AppImage --appimage-extract-and-run
```

AppImage needs `xdotool` on the host for text insertion — `sudo apt install xdotool` (or `ydotool`/`wtype` on
Wayland).

**Portable tarball** — both binaries, no package manager:

```bash
tar -xzf portable/flowvoice-0.1.0-linux-x86_64.tar.gz
cd flowvoice-0.1.0-linux-x86_64 && ./flowvoice-desktop     # the app
./flowvoice --help                                         # the CLI
# optional: the launcher
mkdir -p ~/.local/share/applications ~/.local/share/icons/hicolor/512x512/apps
cp flowvoice.desktop ~/.local/share/applications/
cp flowvoice.png ~/.local/share/icons/hicolor/512x512/apps/
```

**From this repository, for the current user only** (builds a release binary and drops a menu + desktop icon):

```bash
./scripts/install-linux.sh              # build, then install
./scripts/install-linux.sh --no-build   # install what is already built
./scripts/install-linux.sh --uninstall
```

### macOS

```bash
# on a Mac, with Xcode command line tools and Node 20+
./scripts/package.sh
open target/release/bundle/dmg/FlowVoice_0.1.0_*.dmg     # drag FlowVoice into Applications
```

Unsigned builds need one visit to **System Settings → Privacy & Security → Accessibility** (add FlowVoice) or macOS
drops every synthetic paste. Remove with `rm -rf /Applications/FlowVoice.app`.

### Windows

```powershell
# on Windows, with the MSVC build tools, Rust and Node 20+
.\scripts\package.sh          # PowerShell: bash for Windows (Git Bash/WSL) or run the two npm/cargo steps by hand
```

Then run `target\release\bundle\msi\FlowVoice_0.1.0_x64_en-US.msi` (or the `…-setup.exe`), which installs to
`%LOCALAPPDATA%\FlowVoice` and adds a Start-menu entry. Uninstall via *Settings → Apps*. Insertion uses PowerShell
`SendKeys`, so nothing extra is needed; SmartScreen warns while the build is unsigned.

The equivalent by hand on any OS:

```bash
npm --prefix apps/flowvoice-desktop install
npm --prefix apps/flowvoice-desktop run tauri build
```

### CLI only, no app

```bash
cargo install --path apps/flowvoice-cli      # puts `flowvoice` in ~/.cargo/bin
flowvoice models                             # fetch English + Bengali models
flowvoice transcribe talk.wav                # or: flowvoice dictate
```

Full details, per-user data locations and packaging notes: [docs/installation.md](docs/installation.md).

## Quick start (development)

```bash
# models: English + Bengali, ~76 MiB, fetched once (the app also does this on first launch)
cargo run --release -p flowvoice-cli -- models

# desktop app
cd apps/flowvoice-desktop && npm install && npm run tauri dev

# or a launcher in the menu and on the desktop (builds release first)
./scripts/install-linux.sh

# or the CLI
./target/release/flowvoice dictate
./target/release/flowvoice transcribe talk.wav
```

Hold **Alt+Space**, speak, release. Models download automatically in the background on first launch, with progress in
the floating widget; nothing leaves the machine afterwards.

## Layout

```
crates/flowvoice-core/        models · audio · engine · text        (TinyASR + tinylid)
crates/flowvoice-refine/      Exact / Refine / Dictionary           (rules, en + bn)
crates/flowvoice-platform/    clipboard · paste · typing · focus    (decisions + effects)
apps/flowvoice-desktop/       Tauri 2 + React (widget + settings + history)
apps/flowvoice-cli/           flowvoice models / transcribe / dictate
apps/flowvoice-benchmark/     realtime + accuracy measurement harness
vendor/tinyasr/               upstream ASR library (Apache-2.0)
benchmark/audio/              the clips the report was measured on
docs/                         the manual
scripts/                      test · coverage · launcher · sample generator
```

## What it does

- **Two languages, decided per dictation.** TinyASR takes exactly one language, so the app buffers the first second,
  asks `tinylid` which of the loaded packs is spoken, and opens a session in that language. Pinning English or
  Bengali skips the guess.
- **Exact and Refine, both at once.** The focused window decides which one runs: a shell or an editor gets the
  recognizer's words untouched, everything else gets fillers dropped, spoken punctuation applied ("comma", "new
  paragraph", "scratch that", "দাঁড়ি", "নতুন লাইন"), sentence case and your dictionary. Pin one processor if you would
  rather it never vary.
- **A real dictionary.** Phrases bias the recognizer before it decodes (`ফ্লোভয়েস`, `FlowVoice`, names, brands);
  replacements rewrite whole words after recognition. The focused window's title is used as context when no phrases
  are set.
- **A widget that shows the truth.** Ink text is final, grey text is the open guess the full-context pass will
  rewrite; the waveform and border show when audio is live; end-of-turn confidence is visible.
- **Insert on end-of-turn.** Clipboard + one paste keystroke (with your clipboard restored), or character typing for
  apps that ignore synthetic paste.
- **History and preferences in plain JSON** in the app's config directory. No telemetry.

## Quality

```bash
./scripts/test.sh         # 76 tests: unit, platform fakes, real-model end-to-end, CLI
./scripts/coverage.sh     # 100% of measured lines, or it fails
```

The coverage gate measures every crate and app module except the files that only perform effects on the OS
(microphone, `curl`/`gzip`/`tar`, clipboard/process spawning, Tauri builder, tray, window APIs, process entry points) —
listed, with reasons, in [docs/testing.md](docs/testing.md).

## Licences

FlowVoice: Apache-2.0. TinyASR library and models: Apache-2.0. Training data mostly YODAS v3 (CC BY 3.0), VAD by
Silero (MIT) — keep the attributions when redistributing. Benchmark audio: see
[benchmark/audio/README.md](benchmark/audio/README.md).