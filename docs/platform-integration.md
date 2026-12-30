# Platform integration: how the text gets into your app

FlowVoice does not inject keys itself: it puts the text on the clipboard and asks the OS to send a paste keystroke,
or types the characters. Which program does that depends on the platform and on what is installed. The Preferences
and About tabs show exactly what was detected on your machine.

## The sequence

1. Recognizer commits the sentence (`Event::Commit`).
2. The mode's processor runs (`Exact` / `Refine`), then the dictionary replacements.
3. The text goes on the clipboard.
4. The paste keystroke is sent to the focused app (60 ms after the clipboard write).
5. **220 ms later** the previous clipboard contents are restored, so FlowVoice does not eat what you had copied.
6. The entry is written to history with the app title and the method used.

Two variants, both on by default options in Preferences:

- **Type characters instead of pasting** — types the text one character at a time. Slower, but works in terminals,
  VMs, games and anything that ignores synthetic Ctrl+V.
- **Put my clipboard back afterwards** — off means the dictation stays on the clipboard afterwards.

## Linux

| What | Tool | Notes |
| --- | --- | --- |
| Clipboard | built in (`arboard`) | X11 and Wayland |
| Paste keystroke | `xdotool key --clearmodifiers ctrl+v` | first choice, X11 |
| | `ydotool key 29:1 47:1 47:0 29:0` | Wayland (needs the ydotool daemon running) |
| | `wtype -M ctrl -k v -m ctrl` | Wayland, wlroots compositors |
| Typing | `xdotool type --clearmodifiers --delay 0 -- TEXT` / `ydotool type` / `wtype` | same order |
| Focused window title | `xdotool getactivewindow getwindowname` | X11 only; context biasing is off without it |
| Global shortcut | X11-style grab (works on GNOME X11, sway/i3, XWayland) | Wayland-native grabs need a portal |
| Capture | `pw-record` (PipeWire) by default, CPAL/ALSA with `--features cpal` | |

```bash
sudo apt install xdotool        # X11
sudo apt install ydotool        # Wayland: then enable its daemon, e.g. systemctl --user enable --now ydotool
```

Some apps need a different paste key: terminals (Ctrl+Shift+V), some Electron apps. If a specific app ignores the
paste, switch to **Type characters instead of pasting** for that dictation.

## macOS

| What | How |
| --- | --- |
| Clipboard | `arboard` (NSPasteboard) |
| Paste keystroke | `osascript -e 'tell application "System Events" to keystroke "v" using command down'` |
| Typing | `osascript` keystroke, escaping `"` and `\` |
| Focused window title | `osascript` (frontmost app name) |
| Global shortcut | Tauri global shortcut (Carbon hotkey) |
| Capture | CPAL / CoreAudio |

**Permission**: the first paste triggers *System Settings → Privacy & Security → Accessibility*. Grant it to
FlowVoice, otherwise macOS silently drops the synthetic keystroke (the app will report `typed`/`paste` as failing, or
you will see nothing happen). Signing and notarization matter here too: an unsigned app has to be allowed by hand.

## Windows

| What | How |
| --- | --- |
| Clipboard | `arboard` |
| Paste keystroke | `powershell -NoProfile -Command "$s = New-Object -ComObject wscript.shell; $s.SendKeys('^v')"` |
| Typing | `SendKeys`, escaping `'`, `+`, `^`, `%` |
| Focused window title | PowerShell + `user32.GetWindowText` |
| Global shortcut | Tauri global shortcut |
| Capture | CPAL / WASAPI |

No extra install is required: PowerShell is part of Windows. SmartScreen warns on an unsigned binary; code signing
is on the roadmap.

## The capability probe

`flowvoice_platform::caps()` answers four questions without doing anything irreversible:

```json
{
  "clipboard": true,
  "paste": "xdotool",
  "typeText": "xdotool",
  "focusedApp": "xdotool",
  "note": ""
}
```

The app shows it in Preferences (badges) and About (a table). If `paste` is `null`, the note tells you what to
install. `flowvoice_platform::insert` then fails with that message instead of silently doing nothing.

## Why clipboard + paste instead of raw key injection

- **Reliability**: paste cannot reorder or drop characters, whatever the keyboard layout, IME or dead keys.
- **Speed**: one keystroke instead of N, so a long sentence lands instantly.
- **Undo**: the target app sees one paste, so one Ctrl+Z removes the whole sentence.
- **Safety**: nothing here needs root, kernel modules or uinput permissions.

The trade-offs are real and known: the clipboard is briefly overwritten (restored), apps that block synthetic paste
need the typing mode, and Wayland compositors may need a portal-based backend for both the shortcut and the paste.

## Troubleshooting

| Symptom | Cause | Fix |
| --- | --- | --- |
| Nothing appears, `insert` badge says `no paste tool` | no `xdotool`/`ydotool`/`wtype` | install one (see above), restart FlowVoice |
| Nothing appears in a terminal | terminal ignores Ctrl+V | Preferences → *Type characters instead of pasting* |
| Nothing appears in a browser field | paste went to the page, not the field | click the field, dictate again |
| Text arrives twice | two paste paths active (shortcut fired twice) | check the shortcut is not also bound by the desktop |
| Clipboard shows the dictation afterwards | restore is off | enable *Put my clipboard back afterwards* |
| Wrong window receives the text | focus moved while dictating | the widget stays on top and never takes focus; if you clicked elsewhere, the text goes there — that is the OS's focus, not FlowVoice's |
| macOS: nothing happens, no error | Accessibility permission missing | System Settings → Privacy & Security → Accessibility |
| Wayland: shortcut does nothing | compositor blocks synthetic grabs | use the tray/widget button, or bind `flowvoice` in the desktop's own shortcut settings |
| Window title missing (no context biasing) | no `xdotool` on Wayland | expected; phrases still work |

## Adding a new way to insert

1. Add a plan function to `crates/flowvoice-platform/src/lib.rs` (`paste_plan`, `type_plan`, `focus_plan`) behind a
   `#[cfg(target_os = …)]` block — plans are pure data, testable with a fake `Effects`.
2. Implement the effect in `system.rs` if a new program is needed.
3. Extend the tests in `crates/flowvoice-platform/src/lib.rs` (`Fake` harness) — the coverage gate requires 100% of
   the plan code.
4. Document it here and in `docs/troubleshooting.md`.

The rule that keeps this maintainable: **decisions in `lib.rs` (tested), effects in `system.rs` (excluded from
coverage)**. See [testing.md](testing.md).