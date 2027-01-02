# Installation

FlowVoice ships as a desktop app (Tauri 2) and a CLI. Both use the same Rust core; the models are shared.

## Requirements

| | Linux | macOS | Windows |
| --- | --- | --- | --- |
| Rust | 1.85+ (edition 2024) | same | same |
| Node | 20+ (UI build only) | same | same |
| Microphone | PipeWire (`pw-record`) by default, or CPAL with `--features cpal` | CPAL (CoreAudio) | CPAL (WASAPI) |
| Insertion | `xdotool` (X11) or `ydotool`/`wtype` (Wayland) | Accessibility permission | PowerShell (built in) |
| Tauri build deps | `webkit2gtk-4.1`, `libsoup-3.0`, `librsvg2`, `libayatana-appindicator3` | Xcode command line tools | MSVC build tools, WebView2 |

Install the Linux pieces (Debian/Ubuntu):

```bash
sudo apt install libwebkit2gtk-4.1-dev libsoup-3.0-dev librsvg2-dev libayatana-appindicator3-dev \
                 xdotool pipewire gzip curl
# optional: capture through ALSA/CPAL instead of pw-record
sudo apt install libasound2-dev
```

On Wayland install `ydotool` (and enable its daemon) or `wtype`. Global shortcuts under Wayland depend on the
compositor; the X11-style grab used here works on GNOME X11, most i3/sway setups and the XWayland path.

## Install files

When a GitHub release is published, Ubuntu, macOS, and Windows workflows build their installers and attach them with
checksums. The Ubuntu workflow also attaches a portable tarball. To build locally:

To manually rebuild an existing release, run the relevant workflow from the Actions tab and enter its exact tag in
`release_tag` (the current default is `v0.1.0`). Use the same tag for every platform; do not add platform suffixes.

```bash
./scripts/package.sh              # bundles for this OS
./scripts/package.sh --portable   # plus a tar.gz with both binaries
```

### Linux (Ubuntu x86-64)

On release, GitHub Actions attaches a `.deb`, an AppImage, a portable tarball and `SHA256SUMS-linux.txt`. Locally,
`./scripts/package.sh --portable` produces these same files.

| Artifact | Path | Size | Installs |
| --- | --- | --- | --- |
| `.deb` | `target/release/bundle/deb/FlowVoice_0.1.0_amd64.deb` | 3.6 MiB | `/usr/bin/flowvoice-desktop`, `/usr/lib/FlowVoice/`, icon, menu entry |
| `.AppImage` | `target/release/bundle/appimage/FlowVoice_0.1.0_amd64.AppImage` | 80.4 MiB | nothing — a single self-contained file |
| `.tar.gz` | `portable/flowvoice-0.1.0-linux-x86_64.tar.gz` | 4.5 MiB | nothing — `flowvoice-desktop`, `flowvoice`, icon, `.desktop`, README |

The `.deb` declares `Depends: xdotool, libwebkit2gtk-4.1-0, libgtk-3-0, libayatana-appindicator3-1`:

```bash
sudo apt install ./FlowVoice_0.1.0_amd64.deb     # or: sudo dpkg -i …, then sudo apt -f install
flowvoice-desktop                                 # runs it; "FlowVoice" is in the menu
sudo apt remove flow-voice                        # uninstall, keeping settings/models
```

AppImage:

```bash
chmod +x FlowVoice_0.1.0_amd64.AppImage && ./FlowVoice_0.1.0_amd64.AppImage
# no FUSE available:
./FlowVoice_0.1.0_amd64.AppImage --appimage-extract-and-run
```

Portable tarball:

```bash
tar -xzf portable/flowvoice-0.1.0-linux-x86_64.tar.gz
cd flowvoice-0.1.0-linux-x86_64
./flowvoice-desktop          # the app
./flowvoice --help           # the CLI
cp flowvoice.desktop ~/.local/share/applications/ && cp flowvoice.png ~/.local/share/icons/hicolor/512x512/apps/
```

The in-repo launcher (`./scripts/install-linux.sh`) is the no-packaging option: it builds a release binary and writes
`~/.local/share/applications/flowvoice.desktop` plus a clickable `~/Desktop/flowvoice.desktop`. Model files are never
inside any package; the app downloads them on first launch (see [models.md](models.md)).

### macOS (built on macOS)

macOS bundles cannot be produced on Linux: the `.app` is assembled with Apple's toolchain and signed with `codesign`,
and the microphone and System Events permissions only exist on a Mac. Build there, or in a macOS CI runner.

**What a Mac needs**

| | |
| --- | --- |
| macOS | 10.15 (Catalina) or newer — the `minimumSystemVersion` in `tauri.conf.json` |
| Xcode Command Line Tools | `xcode-select --install`; provides `clang`, `codesign`, `hdiutil`. The full Xcode app is not required |
| Rust | 1.85+ from <https://rustup.rs>, plus the target for the machine's architecture |
| Node | 20+, for the UI build only |
| Tauri deps | none beyond the above: WebKit is the system framework, `cpal` links CoreAudio directly |
| Disk | ~6 GiB for `target/`, plus ~83 MiB of models that download on first run |

Nothing else is installed: no Homebrew packages, no `osascript` add-on (it ships with macOS), no audio SDK.

```bash
# once
xcode-select --install
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
rustup target add aarch64-apple-darwin          # Apple silicon; x86_64-apple-darwin for Intel
node --version                                  # 20+

# every build
./scripts/package.sh                            # .app + .dmg in target/release/bundle/
open target/release/bundle/dmg/FlowVoice_0.1.0_*.dmg    # drag FlowVoice into /Applications
```

The release workflow builds a universal (Apple silicon + Intel) DMG on GitHub Actions and uploads it, together with
its `.sha256` checksum, to the published GitHub release. The build is unsigned and not notarized.

Apple silicon and Intel in one download, if both targets are installed:

```bash
npm --prefix apps/flowvoice-desktop run tauri build -- --target universal-apple-darwin
```

Artifacts: `target/release/bundle/macos/FlowVoice.app` and `target/release/bundle/dmg/FlowVoice_0.1.0_<arch>.dmg`.

**Permissions the first run asks for** — both are in `Info.plist`, so macOS shows a prompt instead of silently refusing:

| Prompt | Why | Where to change it later |
| --- | --- | --- |
| Microphone | recording while the shortcut is held | System Settings → Privacy & Security → Microphone |
| System Events / Accessibility | the paste keystroke that inserts the text | System Settings → Privacy & Security → Accessibility |

The app is ad-hoc signed by Tauri, so Gatekeeper warns on first open: right-click → Open, or
`xattr -dr com.apple.quarantine /Applications/FlowVoice.app`. For distribution, set `bundle.macOS.signingIdentity` and
notarize; `entitlements.plist` already declares `com.apple.security.device.audio-input` and
`com.apple.security.automation.apple-events`, which hardened runtime requires.

Uninstall: `rm -rf /Applications/FlowVoice.app` (settings and models stay in `~/Library/Application Support`
and `~/.local/share/flowvoice`).

### Windows (built on Windows)

The release workflow builds the MSI and NSIS installer on Windows and uploads them with `SHA256SUMS-windows.txt`.
They cannot be produced on Linux: they are assembled by WiX and NSIS against MSVC output.

**What a Windows machine needs**

| | |
| --- | --- |
| Windows | 10 (1809+) or 11, x64 or arm64 |
| Visual Studio Build Tools 2022 | the **Desktop development with C++** workload — MSVC, the Windows SDK and `link.exe`. No full Visual Studio required |
| Rust | 1.85+, the `x86_64-pc-windows-msvc` toolchain (rustup's default on Windows) |
| Node | 20+, for the UI build only |
| WebView2 | preinstalled on Windows 11 and up-to-date Windows 10; otherwise the installer fetches the bootstrapper (`bundle.windows.webviewInstallMode` in `tauri.conf.json`) |
| Disk | ~6 GiB for `target\`, plus ~83 MiB of models on first run |
| Bundle tools | WiX and NSIS are downloaded by Tauri on the first `tauri build`; nothing to install by hand |

```powershell
winget install --id Rustlang.Rustup
winget install --id OpenJS.NodeJS.LTS
winget install --id Microsoft.VisualStudio.2022.BuildTools --override "--wait --quiet --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended"

git clone https://github.com/SagarKarmoker/FlowVoice
cd FlowVoice
bash scripts/package.sh        # Git Bash, or run the two steps by hand:
npm --prefix apps/flowvoice-desktop install
npm --prefix apps/flowvoice-desktop run tauri build
```

Artifacts: `target\release\bundle\msi\FlowVoice_0.1.0_x64_en-US.msi` (WiX) and
`target\release\bundle\nsis\FlowVoice_0.1.0_x64-setup.exe`. Both install to `%LOCALAPPDATA%\FlowVoice` with a
Start-menu entry; uninstall from *Settings → Apps*.

**What Windows already has, and what it does not**

| Need | Windows | Note |
| --- | --- | --- |
| Microphone | WASAPI through `cpal` | no permission prompt; *Settings → Privacy → Microphone* must allow desktop apps |
| Insertion | PowerShell `SendKeys` (`^v`) | built in, nothing to install; the app restores the previous clipboard itself |
| Focused window title | PowerShell | same call as insertion |
| Downloads | `curl.exe` | ships with Windows 10 1803+ |
| Decompression | `tar.exe` (bsdtar) | Windows has no `gzip`, so `download.rs` extracts the model packs with `tar -xzf … -O` |
| Models, settings | `%LOCALAPPDATA%\flowvoice\models`, `%APPDATA%\com.flowvoice.desktop` | `LOCALAPPDATA`/`USERPROFILE` are read when `XDG_DATA_HOME`/`HOME` are unset |

Unsigned builds trigger SmartScreen ("Windows protected your PC" → *More info* → *Run anyway*). Signing needs an
Authenticode certificate and `bundle.windows.certificateThumbprint` / `digestAlgorithm` in `tauri.conf.json`.

### By hand, on any OS

```bash
npm --prefix apps/flowvoice-desktop install
npm --prefix apps/flowvoice-desktop run tauri build          # bundles for the current OS
cargo build --release -p flowvoice-desktop -p flowvoice-cli  # just the binaries
```

## Build and run

```bash
git clone git@github.com-personal:SagarKarmoker/FlowVoice.git
cd FlowVoice

# 1. models, shared by everything (~76 MiB, ~270 MiB on disk)
cargo run --release -p flowvoice-cli -- models

# 2. desktop app (development: hot reload)
cd apps/flowvoice-desktop
npm install
npm run tauri dev

# 3. or a packaged build
npm run tauri build      # bundles land in apps/flowvoice-desktop/src-tauri/target/release/bundle
```

The dev server runs on **port 1421** (the default 1420 is often taken by other Vite projects; change both
`vite.config.ts` and `devUrl` in `tauri.conf.json` if you need another).

Release binaries:

```bash
cargo build --release
./target/release/flowvoice-desktop      # the app
./target/release/flowvoice              # the CLI
```

## Launcher (the "button" to start it)

```bash
./scripts/install-linux.sh                # build + menu entry + desktop icon
./scripts/install-linux.sh --no-build     # install what is already built
./scripts/install-linux.sh --uninstall
```

This writes `~/.local/share/applications/flowvoice.desktop`, copies the icon into the user icon theme, and drops a
clickable `flowvoice.desktop` on the Desktop directory (marked trusted for GNOME, so a double click runs it). The
app also lives in the tray, and the widget has a **Talk** button, so there are four ways in: menu/shortcut, tray,
widget button, global hotkey.

macOS and Windows get the same thing from the bundle: `FlowVoice.app` in `/Applications`, an `.msi` in the Start
menu.

## First run

1. Models download automatically (English `en-ru-uk.tzf` + Bengali `bn.tzf` + VAD/LID/paragraph), progress appears in
   the widget and the Dictation tab. Nothing else needs the network afterwards.
2. `Alt+Space` (or your configured shortcut) starts a dictation. Hold, speak, release.
3. If text does not appear, run the CLI once to confirm the core works, then read
   [platform-integration.md](platform-integration.md#troubleshooting).

## Per-user data

| Path | Contents | Override |
| --- | --- | --- |
| `$XDG_DATA_HOME/flowvoice/models` | models | `FLOWVOICE_DIR`, or `--dir` for the CLI |
| `$XDG_CONFIG_HOME/com.flowvoice.desktop/settings.json` | preferences | — |
| `$XDG_CONFIG_HOME/com.flowvoice.desktop/history.json` | dictation history | — |

On macOS the config directory is `~/Library/Application Support/com.flowvoice.desktop`; on Windows
`%APPDATA%\com.flowvoice.desktop`.

## Updating TinyASR

`vendor/tinyasr` is a copy of the upstream crate (Apache-2.0). The upstream repository also carries ~200+ MiB of
model files, so a normal `git clone` is wasteful; use a partial clone:

```bash
git clone --filter=blob:none --depth 1 --no-checkout https://github.com/dkaraush/tinyasr.git /tmp/tinyasr
cd /tmp/tinyasr && git sparse-checkout init --cone && git sparse-checkout set src include
git checkout main
cp -r src include Cargo.toml LICENSE README.md <repo>/vendor/tinyasr/
```

Then `cargo test --workspace` and `./scripts/coverage.sh`. Model files are versioned with the library: a new
`tinyasr` may refuse old `.tzf` files, in which case re-run `flowvoice models` after deleting `models/*.tzf`.

## Optional: capture through CPAL on Linux

```bash
sudo apt install libasound2-dev
cargo build --release --features flowvoice-core/cpal -p flowvoice-desktop
```

CPAL uses ALSA directly, which is what you want on non-PipeWire systems or when `pw-record` is unavailable.
macOS/Windows need no flag: `audio/mic_cpal.rs` is compiled there unconditionally.